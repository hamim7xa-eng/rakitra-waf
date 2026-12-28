#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Tries the Helm chart from outside a cluster, through its load balancer, while pods and a node
# go away (OP-18, OP-19, NF-01).
# Usage: tests/k8s/external.sh <image repository> <image tag>
#
# Run it on a machine that is not part of the cluster, with kubectl, helm, openssl and curl. The
# cluster needs a control plane that runs no Rakitra WAF, three other nodes that have the image,
# and a load balancer that this machine can reach.
#
# TRAFFIC_POLICY is the externalTrafficPolicy of the service, Local by default. Local keeps the
# address of the visitor. With a load balancer that moves an address between nodes, such as
# MetalLB in layer 2 mode, replacing a pod can then stop requests for a moment: up to 30 failed
# requests (3 seconds) pass. With Cluster, none may fail.
#
# NODE_OFF names a command that switches a node off without warning. It gets the name and the
# address of the node. Without it, that part is skipped. The node is not switched on again.
#
# It creates and deletes the namespaces rk-waf and rk-shop. Use a cluster that is only for tests.
set -euo pipefail

repository=${1:?give the image repository}
tag=${2:?give the image tag}
policy=${TRAFFIC_POLICY:-Local}
allowed=0
[ "$policy" = Local ] && allowed=30
chart=$(cd "$(dirname "$0")/../.." && pwd)/deploy/helm/rakitra-waf
work=$(mktemp -d)
passed=0
failed=0

cleanup() {
    rm -rf "$work"
    [ -n "${KEEP:-}" ] && return
    helm uninstall waf -n rk-waf >/dev/null 2>&1 || true
    kubectl delete namespace rk-waf rk-shop --timeout=3m >/dev/null 2>&1 || true
}
trap cleanup EXIT

section() { echo; echo "== $*"; }
ok() { passed=$((passed + 1)); echo "  ok    $1"; }
bad() { failed=$((failed + 1)); echo "  FAIL  $1"; }

section "Preparing"
for namespace in rk-waf rk-shop; do
    kubectl create namespace "$namespace" --dry-run=client -o yaml | kubectl apply -f - >/dev/null
done
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=shop.test \
    -addext subjectAltName=DNS:shop.test -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
kubectl create secret tls shop-tls -n rk-shop --cert="$work/tls.crt" --key="$work/tls.key" >/dev/null
kubectl apply -n rk-shop -f - >/dev/null <<YAML
apiVersion: apps/v1
kind: Deployment
metadata: { name: shop }
spec:
  replicas: 3
  selector: { matchLabels: { app: shop } }
  template:
    metadata: { labels: { app: shop } }
    spec:
      # Gone quickly when its node is lost, so that the test is about Rakitra WAF.
      tolerations:
        - { key: node.kubernetes.io/unreachable, operator: Exists, effect: NoExecute, tolerationSeconds: 10 }
      affinity:
        podAntiAffinity:
          preferredDuringSchedulingIgnoredDuringExecution:
            - weight: 100
              podAffinityTerm: { topologyKey: kubernetes.io/hostname, labelSelector: { matchLabels: { app: shop } } }
      containers:
        - name: nginx
          image: nginx:stable-alpine
          lifecycle: { preStop: { sleep: { seconds: 5 } } }
---
apiVersion: v1
kind: Service
metadata: { name: shop }
spec:
  selector: { app: shop }
  ports: [{ port: 80 }]
---
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: shop
  annotations: { rakitra.io/mode: block }
spec:
  ingressClassName: rakitra
  tls: [{ hosts: [shop.test], secretName: shop-tls }]
  rules:
    - host: shop.test
      http:
        paths:
          - { path: /, pathType: Prefix, backend: { service: { name: shop, port: { number: 80 } } } }
YAML
cat >"$work/values.yaml" <<'YAML'
replicas: 2
ingressController: { enabled: true }
affinity:
  nodeAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      nodeSelectorTerms:
        - matchExpressions: [{ key: node-role.kubernetes.io/control-plane, operator: DoesNotExist }]
  podAntiAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      - topologyKey: kubernetes.io/hostname
        labelSelector: { matchLabels: { app.kubernetes.io/name: rakitra-waf } }
YAML
kubectl rollout status -n rk-shop deployment/shop --timeout=5m >/dev/null
helm upgrade --install waf "$chart" -n rk-waf --values "$work/values.yaml" \
    --set image.repository="$repository" --set image.tag="$tag" \
    --set service.externalTrafficPolicy="$policy" --wait --timeout 5m >/dev/null
ready() { kubectl rollout status -n rk-waf deployment/waf-rakitra-waf --timeout=5m >/dev/null; }
ready
address=
for _ in $(seq 60); do
    address=$(kubectl get service -n rk-waf waf-rakitra-waf -o jsonpath='{.status.loadBalancer.ingress[0].ip}')
    [ -n "$address" ] && break
    sleep 2
done
[ -n "$address" ] || { echo "the load balancer gave no address" >&2; exit 1; }
echo "  load balancer: $address, externalTrafficPolicy $policy"

request() {
    curl -s -o /dev/null -w '%{http_code}' --max-time 2 --cacert "$work/tls.crt" \
        --resolve "shop.test:443:$address" "https://shop.test$1" 2>/dev/null || true
}
expect() {
    local name=$1 wanted=$2 path=$3 got=
    for _ in $(seq 30); do
        got=$(request "$path")
        [ "$got" = "$wanted" ] && { ok "$name"; return; }
        sleep 2
    done
    bad "$name: status $got instead of $wanted"
}

section "From outside, through the load balancer"
expect "a request reaches the application" 200 /
expect "an attack is blocked" 403 '/?q=%3Cscript%3Ealert(1)%3C%2Fscript%3E'
source=$(ip -4 route get "$address" | grep -o 'src [0-9.]*' | cut -d' ' -f2)
pods() { kubectl get pods -n rk-waf -o name; }
seen=
for pod in $(pods); do
    seen="$seen$(kubectl exec -n rk-waf "$pod" -- /usr/bin/rakitra-waf events list --json 2>/dev/null || true)"
done
case "$policy $seen" in
    Cluster*) echo "  not checked: Cluster hides the address of the visitor" ;;
    *"\"$source\""*) ok "the address of the visitor is kept ($source)" ;;
    *) bad "the address of the visitor, $source, is not in the events" ;;
esac
sleep 15

# Ten requests a second, each with the time it was sent.
load() {
    local until=$((SECONDS + $1))
    while [ "$SECONDS" -lt "$until" ]; do
        echo "$(date +%s) $(request /)"
        sleep 0.1
    done
}
# during <name> <seconds> <command...>: at most $allowed requests may fail.
during() {
    local name=$1 seconds=$2
    shift 2
    load "$seconds" >"$work/load" &
    local pid=$!
    sleep 3
    "$@" >/dev/null 2>&1 || bad "$name: the command failed"
    wait "$pid"
    local total errors
    total=$(wc -l <"$work/load")
    errors=$(grep -vc ' 200$' "$work/load" || true)
    if [ "$errors" -le "$allowed" ]; then
        ok "$name: $errors of $total requests failed"
    else
        bad "$name: $errors of $total requests failed"
    fi
}

section "Pods are replaced"
first_pod() { pods | head -n 1; }
during "one pod is deleted" 40 kubectl delete -n rk-waf "$(first_pod)"
ready
during "a rolling restart" 60 kubectl rollout restart -n rk-waf deployment/waf-rakitra-waf
ready

section "A node is drained"
sleep 15
node=$(kubectl get pods -n rk-waf -o jsonpath='{.items[0].spec.nodeName}')
during "node $node is drained" 90 kubectl drain "$node" --ignore-daemonsets --delete-emptydir-data --timeout=80s
kubectl uncordon "$node" >/dev/null
ready

section "A node is lost"
if [ -z "${NODE_OFF:-}" ]; then
    echo "  skipped: NODE_OFF is not set"
else
    sleep 15
    node=$(kubectl get pods -n rk-waf -o jsonpath='{.items[0].spec.nodeName}')
    node_ip=$(kubectl get node "$node" -o jsonpath='{.status.addresses[?(@.type=="InternalIP")].address}')
    load 150 >"$work/load" &
    pid=$!
    sleep 5
    $NODE_OFF "$node" "$node_ip" >/dev/null 2>&1 || true
    off=$(date +%s)
    wait "$pid"
    total=$(wc -l <"$work/load")
    errors=$(grep -vc ' 200$' "$work/load" || true)
    last=$(grep -v ' 200$' "$work/load" | tail -n 1 | cut -d' ' -f1 || true)
    outage=0
    [ -n "$last" ] && outage=$((last - off))
    echo "  node $node switched off: $errors of $total requests failed, the last $outage s after"
    # When they failed, in seconds after the node was lost, and with which status.
    grep -v ' 200$' "$work/load" | awk -v off="$off" '{ printf " +%d:%s", $1 - off, $2 } END { if (NR) print "" }'
    if [ "$outage" -le 60 ]; then
        ok "the other replica takes over within a minute"
    else
        bad "requests still failed $outage s after the node was lost"
    fi
    expect "attacks are still blocked" 403 '/?q=%3Cscript%3Ealert(1)%3C%2Fscript%3E'
fi

echo
echo "$passed passed, $failed failed"
[ "$failed" = 0 ]
