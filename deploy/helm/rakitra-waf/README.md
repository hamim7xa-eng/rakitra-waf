# Rakitra WAF Helm chart

```bash
# As a gateway in front of a service
helm install waf deploy/helm/rakitra-waf --set image.repository=registry.example/rakitra-waf \
  --values my-values.yaml

# As an Ingress controller
helm install waf deploy/helm/rakitra-waf --set ingressController.enabled=true
```

An Ingress uses `ingressClassName: rakitra`. The annotation `rakitra.io/mode: block` makes that
host block attacks. Without it, attacks are only detected.

Limits: one backend per host (path `/`), the Ingress status is not filled in, and only HTTPRoute
is read from the Gateway API.
