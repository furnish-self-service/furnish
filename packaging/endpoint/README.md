# Deploy the Furnish endpoint

Use this Docker Compose deployment to give remote users read-only access to approved GitLab collections through your identity provider. The reverse proxy also accepts authenticated installation reports and forwards them to an OpenTelemetry receiver.

Start with the [deployment guide](../../docs/site/endpoint.md) or [read it online](https://furnish-self-service.github.io/docs/alpha/endpoint.html). Configure one proxy, verify access with a test account, then add a reporting backend if needed.

| Path | What it is |
| --- | --- |
| [`docker-compose.yml`](docker-compose.yml) | oauth2-proxy and the OpenTelemetry Collector, used with every proxy |
| [`collector/collector.yaml`](collector/collector.yaml) | Where reports go |
| [`vector/`](vector) | Optional: Vector instead of the Collector |
| [`furnish.json`](furnish.json) | Example discovery document |
| [`.env.example`](.env.example) | Settings to copy into `.env` |
| [`reports/`](reports) | Optional: Loki and Grafana with a dashboard of the reports |
| [`caddy/`](caddy), [`nginx/`](nginx), [`traefik/`](traefik), [`envoy/`](envoy), [`haproxy/`](haproxy) | One proxy each: its configuration and `compose.yml` |

Start with one proxy:

```sh
docker compose -f docker-compose.yml -f caddy/compose.yml up -d
```

[`tests/endpoint/run.sh`](../../tests/endpoint/run.sh) tests these files (`PROXY=nginx` for
another proxy); CI runs it for all five.
