---
title: Route reports to your logging platform
order: 42
group: Administrators
previous: endpoint
---
# Route reports to your logging platform

Use the [endpoint](endpoint.md) to authenticate reports before forwarding them. If you already collect OpenTelemetry logs, configure your existing receiver. To run a local dashboard, [deploy Loki and Grafana](#look-at-the-reports).

## Reports

Furnish sends JSON over OTLP/HTTP. The proxy forwards requests to `receiver`, the [OpenTelemetry Collector](https://opentelemetry.io/docs/collector/) in the reference deployment. The Collector adds the identity supplied by the proxy to each event.

Run `docker compose logs receiver` and confirm that you see one JSON line per request. Then replace `file/stdout` with the [exporter](https://opentelemetry.io/docs/collector/components/exporter/) for your backend, such as `otlp_http`, `elasticsearch`, `splunk_hec` or `loki`.

@include packaging/endpoint/collector/collector.yaml

To use a receiver you already run, such as Grafana Alloy, point the proxy at it instead of `receiver:4318`. It must add the `X-Furnish-User` header to each record and drop user attributes the client sent, like the processors above. Without that, a client could name any user.

<a id="vector-instead-of-the-collector"></a>

### Forward reports with Vector

`vector/compose.yml` replaces the Collector with [Vector](https://vector.dev). Vector's `opentelemetry` source takes only protobuf, so an `http_server` source reads Furnish's JSON and makes one event per log record. Add the file after the proxy's: `docker compose -f docker-compose.yml -f caddy/compose.yml -f vector/compose.yml up -d`. Replace the `stdout` sink with the [sink](https://vector.dev/docs/reference/configuration/sinks/) for your logging platform. The Loki add-on below uses the Collector.

@include packaging/endpoint/vector/vector.yaml

## Look at the reports

Follow the [Loki and Grafana setup](https://github.com/furnish-self-service/furnish/tree/main/packaging/endpoint/reports) for the Compose commands, dashboard and retention settings.
