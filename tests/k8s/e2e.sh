#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Tries the Helm chart and the Ingress and Gateway API controller on a real cluster (OP-18, OP-19).
# Usage: tests/k8s/e2e.sh <image repository> <image tag>
#
# Needs kubectl, helm, openssl and curl, and a cluster that already has the image, for example:
#   kind create cluster --name rakitra
#   docker build -f deploy/docker/Dockerfile -t rakitra-waf:e2e .
#   kind load docker-image rakitra-waf:e2e --name rakitra
#   tests/k8s/e2e.sh rakitra-waf e2e
#
# GATEWAY_API_CRDS can name a local copy of standard-install.yaml. KEEP=1 leaves everything.
#
# It creates and deletes the namespaces rk-waf, rk-shop and rk-other, an IngressClass, a
# GatewayClass and the Gateway API CRDs. Use a cluster that is only for tests.
set -euo pipefail

repository=${1:?give the image repository}
tag=${2:?give the image tag}
root=$(cd "$(dirname "$0")/../.." && pwd)
chart=$root/deploy/helm/rakitra-waf
gateway_api=${GATEWAY_API_VERSION:-v1.4.1}
work=$(mktemp -d)
passed=0
failed=0

cleanup() {
    rm -rf "$work"
    [ -n "${KEEP:-}" ] && return
    helm uninstall waf -n rk-waf >/dev/null 2>&1 || true
    # Waits, so that the next run does not meet what is left of this one.
    kubectl delete namespace rk-waf rk-shop rk-other --timeout=3m >/dev/null 2>&1 || true
    kubectl delete gatewayclass rakitra >/dev/null 2>&1 || true
}
trap cleanup EXIT

section() { echo; echo "== $*"; }
ok() { passed=$((passed + 1)); echo "  ok    $1"; }
bad() { failed=$((failed + 1)); echo "  FAIL  $1"; }
# Why a request failed: the message of curl, and the last lines of the log.
explain() {
    kubectl exec -n rk-shop client -- curl -sS -o /dev/null --max-time 5 "$@" 2>&1 | sed 's/^/        /' || true
    kubectl logs -n rk-waf deploy/waf-rakitra-waf -c rakitra-waf --tail=20 2>/dev/null |
        grep -E 'WARN|ERROR' | sed 's/^/        /' || true
}

# The status of a request, sent from a pod inside the cluster.
status() {
    kubectl exec -n rk-shop client -- curl -s -o /dev/null -w '%{http_code}' --max-time 5 "$@" 2>/dev/null || true
}
body() {
    kubectl exec -n rk-shop client -- curl -s --max-time 5 "$@" 2>/dev/null || true
}
# Waits up to a minute, because the controller looks every 10 seconds.
expect() {
    local name=$1 wanted=$2 got=
    shift 2
    for _ in $(seq 30); do
        got=$(status "$@")
        [ "$got" = "$wanted" ] && { ok "$name"; return; }
        sleep 2
    done
    bad "$name: status $got instead of $wanted"
    explain "$@"
}
expect_body() {
    local name=$1 wanted=$2 got=
    shift 2
    for _ in $(seq 30); do
        got=$(body "$@")
        [ "$got" = "$wanted" ] && { ok "$name"; return; }
        sleep 2
    done
    bad "$name: answer \"$got\" instead of \"$wanted\""
    explain "$@"
}

install_waf() {
    helm upgrade --install waf "$chart" -n rk-waf --reset-values \
        --set image.repository="$repository" --set image.tag="$tag" \
        --set service.type=ClusterIP --wait --timeout 3m "$@" >/dev/null
    kubectl rollout status -n rk-waf deployment/waf-rakitra-waf --timeout=3m >/dev/null
}

# A web server that answers with its own name.
backend() {
    local namespace=$1 name=$2
    kubectl apply -n "$namespace" -f - >/dev/null <<YAML
apiVersion: v1
kind: ConfigMap
metadata: { name: $name }
data:
  default.conf: |
    server { listen 80; default_type text/plain; location / { return 200 "$name"; } }
---
apiVersion: apps/v1
kind: Deployment
metadata: { name: $name }
spec:
  selector: { matchLabels: { app: $name } }
  template:
    metadata: { labels: { app: $name } }
    spec:
      containers:
        - name: nginx
          image: nginx:stable-alpine
          volumeMounts: [{ name: conf, mountPath: /etc/nginx/conf.d }]
      volumes: [{ name: conf, configMap: { name: $name } }]
---
apiVersion: v1
kind: Service
metadata: { name: $name }
spec:
  selector: { app: $name }
  ports: [{ name: web, port: 8000, targetPort: 80 }]
YAML
    kubectl rollout status -n "$namespace" "deployment/$name" --timeout=3m >/dev/null
}

attack='/?q=%3Cscript%3Ealert(1)%3C%2Fscript%3E'
waf=waf-rakitra-waf.rk-waf.svc.cluster.local

section "Preparing"
# A cluster may bring the Gateway API itself. Otherwise it is fetched first, so that a bad
# connection stops the test before it starts.
crds=
if ! kubectl get crd httproutes.gateway.networking.k8s.io >/dev/null 2>&1; then
    crds=${GATEWAY_API_CRDS:-$work/gateway-api.yaml}
    [ -n "${GATEWAY_API_CRDS:-}" ] || curl -fsSL --retry 5 --retry-all-errors -o "$crds" \
        "https://github.com/kubernetes-sigs/gateway-api/releases/download/$gateway_api/standard-install.yaml"
fi
for namespace in rk-waf rk-shop rk-other; do
    kubectl create namespace "$namespace" --dry-run=client -o yaml | kubectl apply -f - >/dev/null
done
backend rk-shop shop
backend rk-shop blog
backend rk-other stray
kubectl run -n rk-shop client --image=curlimages/curl:8.17.0 --restart=Never --command -- sleep 3600 >/dev/null 2>&1 || true
kubectl wait -n rk-shop --for=condition=Ready pod/client --timeout=3m >/dev/null

section "Gateway mode"
cat >"$work/gateway.yaml" <<YAML
config:
  apps:
    - name: shop
      domains: [shop.test]
      upstreams: [shop.rk-shop.svc.cluster.local:8000]
      mode: block
YAML
install_waf --values "$work/gateway.yaml"
ok "the pod becomes ready"
expect_body "a request reaches the service" shop -H 'Host: shop.test' "http://$waf/"
expect "an attack is blocked" 403 -H 'Host: shop.test' "http://$waf$attack"
expect "an unknown host is refused" 421 -H 'Host: nobody.test' "http://$waf/"

section "Persistence"
install_waf --values "$work/gateway.yaml" --set persistence.enabled=true --set persistence.size=1Gi
expect "an attack is blocked with a volume" 403 -H 'Host: shop.test' "http://$waf$attack"
sleep 5
events() { kubectl exec -n rk-waf deploy/waf-rakitra-waf -c rakitra-waf -- /usr/bin/rakitra-waf events list --json 2>/dev/null | { grep -o '"id"' || true; } | wc -l; }
before=$(events)
kubectl rollout restart -n rk-waf deployment/waf-rakitra-waf >/dev/null
kubectl rollout status -n rk-waf deployment/waf-rakitra-waf --timeout=3m >/dev/null
after=$(events)
if [ "$before" -gt 0 ] && [ "$after" -ge "$before" ]; then
    ok "events survive a new pod ($before before, $after after)"
else
    bad "events after a new pod: $before before, $after after"
fi
helm uninstall waf -n rk-waf >/dev/null

section "Ingress controller"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=shop.test \
    -addext subjectAltName=DNS:shop.test -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
kubectl create secret tls shop-tls -n rk-shop --cert="$work/tls.crt" --key="$work/tls.key" >/dev/null
install_waf --set ingressController.enabled=true
ingress() {
    local namespace=$1 name=$2 host=$3 service=$4 port=$5 mode=$6 tls=${7:-}
    kubectl apply -n "$namespace" -f - >/dev/null <<YAML
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: $name
  annotations: { rakitra.io/mode: $mode }
spec:
  ingressClassName: rakitra
  ${tls:+tls: [{ hosts: [$host], secretName: $tls \}]}
  rules:
    - host: $host
      http:
        paths:
          - path: /
            pathType: Prefix
            backend: { service: { name: $service, port: { $port } } }
YAML
}
ingress rk-shop shop shop.test shop "number: 8000" block shop-tls
ingress rk-shop blog blog.test blog "name: web" detect
expect "HTTP is sent to HTTPS when there is a certificate" 308 -H 'Host: shop.test' "http://$waf/"
ip=$(kubectl get service -n rk-waf waf-rakitra-waf -o jsonpath='{.spec.clusterIP}')
secure=(--cacert /tmp/ca.crt --resolve "shop.test:443:$ip")
kubectl exec -i -n rk-shop client -- sh -c 'cat >/tmp/ca.crt' <"$work/tls.crt"
copied=$(kubectl exec -n rk-shop client -- cat /tmp/ca.crt)
[ "$copied" = "$(cat "$work/tls.crt")" ] || bad "the test could not copy the certificate to the client"
expect_body "HTTPS with the certificate of the secret" shop "${secure[@]}" https://shop.test/
expect "an attack is blocked (mode block)" 403 "${secure[@]}" "https://shop.test$attack"
expect_body "a named service port is found" blog -H 'Host: blog.test' "http://$waf/"
expect "an attack is only detected (mode detect)" 200 -H 'Host: blog.test' "http://$waf$attack"
ingress rk-shop blog blog.test blog "name: web" block
expect "a changed annotation is followed" 403 -H 'Host: blog.test' "http://$waf$attack"
ingress rk-other steal blog.test stray "number: 8000" block
sleep 15
expect_body "a newer object cannot take over a host" blog -H 'Host: blog.test' "http://$waf/"
kubectl delete ingress -n rk-shop blog >/dev/null
kubectl delete ingress -n rk-other steal >/dev/null
expect "a deleted Ingress is no longer served" 421 -H 'Host: blog.test' "http://$waf/"

section "Failover with two replicas"
install_waf --set ingressController.enabled=true --set replicas=2
# The certificate is read again by the new pods.
ip=$(kubectl get service -n rk-waf waf-rakitra-waf -o jsonpath='{.spec.clusterIP}')
secure=(--cacert /tmp/ca.crt --resolve "shop.test:443:$ip")
expect_body "the replicas serve the Ingress" shop "${secure[@]}" https://shop.test/
sleep 15
# Ten requests a second while the pods are replaced.
load() {
    kubectl exec -n rk-shop client -- sh -c "
        for i in \$(seq $1); do
            curl -s -o /dev/null -w '%{http_code}\n' --max-time 2 --cacert /tmp/ca.crt \
                --resolve shop.test:443:$ip https://shop.test/
            sleep 0.1
        done" 2>/dev/null || true
}
during() {
    local name=$1
    shift
    load 300 >"$work/load" &
    local pid=$!
    sleep 3
    "$@" >/dev/null
    wait "$pid"
    local total errors
    total=$(wc -l <"$work/load")
    errors=$(grep -vc '^200$' "$work/load" || true)
    if [ "$errors" = 0 ]; then
        ok "$name: $total requests, none failed"
    else
        bad "$name: $errors of $total requests failed ($(grep -v '^200$' "$work/load" | sort | uniq -c | tr '\n' ' '))"
    fi
}
one_pod() { kubectl get pods -n rk-waf -o name | head -n 1; }
during "one pod is deleted" kubectl delete -n rk-waf "$(one_pod)"
kubectl rollout status -n rk-waf deployment/waf-rakitra-waf --timeout=3m >/dev/null
during "a rolling restart" kubectl rollout restart -n rk-waf deployment/waf-rakitra-waf
kubectl rollout status -n rk-waf deployment/waf-rakitra-waf --timeout=3m >/dev/null
kubectl delete ingress -n rk-shop shop >/dev/null
helm uninstall waf -n rk-waf >/dev/null

section "Controller limited to one namespace"
install_waf --set ingressController.enabled=true --set ingressController.namespace=rk-shop
ingress rk-shop shop shop.test shop "number: 8000" block
ingress rk-other stray stray.test stray "number: 8000" block
expect_body "its own namespace is served" shop -H 'Host: shop.test' "http://$waf/"
expect "another namespace is not" 421 -H 'Host: stray.test' "http://$waf/"
kubectl delete ingress -n rk-shop shop >/dev/null
kubectl delete ingress -n rk-other stray >/dev/null
helm uninstall waf -n rk-waf >/dev/null

section "Gateway API"
[ -z "$crds" ] || kubectl apply --server-side -f "$crds" >/dev/null
kubectl wait --for=condition=Established crd/httproutes.gateway.networking.k8s.io --timeout=1m >/dev/null
install_waf --set ingressController.enabled=true --set ingressController.gatewayApi=true
kubectl apply -f - >/dev/null <<YAML
apiVersion: gateway.networking.k8s.io/v1
kind: GatewayClass
metadata: { name: rakitra }
spec: { controllerName: rakitra.io/waf }
---
apiVersion: gateway.networking.k8s.io/v1
kind: Gateway
metadata: { name: edge, namespace: rk-shop }
spec:
  gatewayClassName: rakitra
  listeners: [{ name: http, port: 80, protocol: HTTP }]
---
apiVersion: gateway.networking.k8s.io/v1
kind: HTTPRoute
metadata:
  name: blog
  namespace: rk-shop
  annotations: { rakitra.io/mode: block }
spec:
  parentRefs: [{ name: edge }]
  hostnames: [route.test]
  rules: [{ backendRefs: [{ name: blog, port: 8000 }] }]
YAML
expect_body "an HTTPRoute is served" blog -H 'Host: route.test' "http://$waf/"
expect "an attack is blocked" 403 -H 'Host: route.test' "http://$waf$attack"
kubectl delete httproute -n rk-shop blog >/dev/null
expect "a deleted HTTPRoute is no longer served" 421 -H 'Host: route.test' "http://$waf/"
helm uninstall waf -n rk-waf >/dev/null

section "Sidecar mode"
cat >"$work/sidecar.yaml" <<YAML
mode: sidecar
sidecar:
  containers: [{ name: app, image: "nginx:stable-alpine" }]
config:
  apps:
    - name: side
      domains: [side.test]
      upstreams: ["127.0.0.1:80"]
      mode: block
YAML
install_waf --values "$work/sidecar.yaml"
expect "a request reaches the application in the same pod" 200 -H 'Host: side.test' "http://$waf/"
expect "an attack is blocked" 403 -H 'Host: side.test' "http://$waf$attack"

echo
echo "$passed passed, $failed failed"
[ "$failed" = 0 ]
