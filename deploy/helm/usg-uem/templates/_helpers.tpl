{{/* Standard chart name + fullname helpers. */}}

{{- define "usg-uem.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "usg-uem.fullname" -}}
{{- printf "%s-%s" .Release.Name .Chart.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "usg-uem.serviceAccountName" -}}
{{- if .Values.serviceAccount.create -}}
  {{- default (include "usg-uem.fullname" .) .Values.serviceAccount.name -}}
{{- else -}}
  {{- default "default" .Values.serviceAccount.name -}}
{{- end -}}
{{- end -}}

{{- define "usg-uem.commonLabels" -}}
app.kubernetes.io/name: {{ include "usg-uem.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}

{{- define "usg-uem.image" -}}
{{- $component := index . 1 -}}
{{- $values := index . 0 -}}
{{- printf "%s/%s:%s-%s" $values.image.registry $values.image.repository $values.image.tag $component -}}
{{- end -}}
