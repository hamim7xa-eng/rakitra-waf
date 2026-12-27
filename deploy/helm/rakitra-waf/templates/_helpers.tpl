{{- define "rakitra-waf.name" -}}
{{- if contains .Chart.Name .Release.Name -}}
{{- .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name .Chart.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}

{{- define "rakitra-waf.selector" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "rakitra-waf.labels" -}}
{{ include "rakitra-waf.selector" . }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version }}
{{- end -}}

{{- define "rakitra-waf.config" -}}
{{- $config := deepCopy .Values.config -}}
{{- with .Values.ingressController -}}
{{- if .enabled -}}
{{- $kubernetes := dict "class" .class "gateway_api" .gatewayApi -}}
{{- if .namespace -}}{{- $_ := set $kubernetes "namespace" .namespace -}}{{- end -}}
{{- $_ := set $config "kubernetes" $kubernetes -}}
{{- end -}}
{{- end -}}
{{- toYaml $config -}}
{{- end -}}
