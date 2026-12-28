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

A stopped pod keeps serving for `shutdownDelaySeconds`, so that requests are not lost while pods are
replaced. This needs Kubernetes 1.30 or newer; on older clusters some requests fail.

With MetalLB in layer 2 mode and `service.externalTrafficPolicy: Local` (the default), replacing the
pod on the node that announces the address still stops requests for about a second. `Cluster` avoids
that, but Rakitra WAF then sees the address of a node instead of the visitor.

Limits: one backend per host (path `/`), the Ingress status is not filled in, and only HTTPRoute
is read from the Gateway API.
