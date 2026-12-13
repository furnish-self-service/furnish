---
title: Monitor app installations
order: 34
group: Administrators
previous: admins
---
# Monitor app installations

Use installation reports to investigate failed updates, identify devices running an unsupported app version and track recovery. Reporting is opt-in. Before enabling it, review the data in each event and decide whether you need a shared [device ID](#machine-identity).

## Reports

Furnish sends OpenTelemetry logs over OTLP/HTTP to your organization’s endpoint. The proxy authenticates the user and passes that identity to the receiver. The receiver discards any client-supplied username and adds the verified identity. Furnish itself sends no username.

The [reference deployment](endpoint.md) uses the OpenTelemetry Collector. You can also forward events to an OTLP receiver such as Grafana Alloy, Vector, Datadog or Grafana Cloud.

For a ready-made view, [connect Loki and Grafana](endpoint-reports.md#look-at-the-reports). The dashboard groups failures by app and shows fallbacks, version mismatches, versions Furnish couldn’t check, deployed Furnish versions and devices that stopped reporting.

### Choose which events to collect

Start with `errors` if you need to troubleshoot installations. Select `all` only if you also need successful operations and daily inventory.

| Value | Reports |
|---|---|
| `off` (default) | none |
| `errors` | Failed installs, updates, removals, catalog syncs, health checks and repairs. Also includes fallback installations and apps outside the [required versions](versions.md#required-versions). |
| `all` | also successful operations and repairs, and once a day the list of installed apps |

Users can review **Settings → Reports to your organization**. Run `furnish reports` to inspect the local queue.

![The Reports to your organization section, set to send failures and fallbacks.](images/reports-setting.webp)

This device policy locks reporting to failures and leaves hostname reporting off by default.

```json
{ "settings": { "reporting": { "value": "errors", "locked": true }, "reportHostname": { "value": false } } }
```

The address's `furnish.json` names where reports go, on the address itself: `"events": "https://furnish.myorg.tld/v1/logs"`. It is the full OTLP logs URL, like `OTEL_EXPORTER_OTLP_LOGS_ENDPOINT`. Each address gets only the reports about its own collections, and the daily list of installed apps only with its apps; with several addresses, each sees its part. Error messages go out without passwords or tokens: Furnish replaces credentials in URLs (`https://user:password@host`), `Bearer` and `Basic` credentials and JWTs with `***`. Furnish keeps reports in `reports/queue.ndjson` in its data folder, readable only by the user, until the address accepts them, at most 5 MB, so computers that are offline report later. If the address answers 429, 502, 503 or 504, Furnish waits as long as `Retry-After` says, or from 1 minute up to 1 hour, and tries again. Reports the address refuses with 400 or 413 are dropped, so they don't hold up the rest.

Each report is one log record. Furnish sets the time it happened, the severity (`ERROR` for failures and for `noneOffered`, `WARN` for fallbacks and for `notAcceptable` and `unknown`, `INFO` otherwise), a short text such as `install acme/vpn failed` and these attributes:

| Attribute | Meaning |
|---|---|
| `service.name`, `service.version` | `furnish` and its version (resource) |
| `os.type`, `os.version` | `windows`, `darwin` or `linux`, and the system's version (resource) |
| `device.id` | The machine policy ID or a random ID for this user on this computer (resource) |
| `host.name` | The computer's name, only with `reportHostname: true` (resource) |
| `user.email` | The signed-in user's email address, added by the receiver from the proxy's header |
| `furnish.event` | `install`, `update`, `uninstall`, `reinstall`, `fallback`, `collectionUpdate`, `requirement`, `inventory`, `revocation` or `check` |
| `furnish.outcome` | `succeeded`, `failed`, `cancelled`; `reported` for an inventory; for a requirement `notAcceptable` (the installed version isn't acceptable, an acceptable one is offered), `noneOffered` (no acceptable version is offered), `unknown` (Furnish can't read the installed version, for example of a program installed outside Furnish) or `acceptable` (acceptable again); for a health check `failed`, `repaired` or `repairFailed` |
| `furnish.app`, `furnish.collection` | The app (`collection/app`) and its collection |
| `furnish.collection.commit` | The collection's commit the app was installed from, or a collection update went to |
| `furnish.step` | The DSC resource name for a health check |
| `furnish.trigger` | `user`, `update` (automatic updates), `autoInstall` or `check` |
| `error.message`, `furnish.duration_ms` | The error message of a failure, and how long it took |
| `furnish.apps` | For an inventory: each installed app as `app` and `status` (`installed` or `needsUpdate`) |
| `furnish.installed_version`, `furnish.offered_version` | For `notAcceptable` and `noneOffered`: the installed version and the newest one offered; for `unknown`, the newest one offered |

Furnish reports a requirement only when it changes, so a computer that stays on a version that isn't acceptable reports it once. It keeps what it reported last in `reports/requirements.json`. The dashboard's panel of devices on a version that isn't acceptable therefore only lists devices that reported within its time range.

Health checks report each due failed test and each repair outcome (`repairFailed` is `ERROR`, `repaired` is `INFO`). Successful routine tests are not reported. The desktop receives safe outcomes from the service and queues them in the existing user reports queue; the sign-in identifies the reporting user, not the actor of a system repair. The service never receives reporting credentials. A lost IPC response can lose a report, but cannot reset the persisted repair budget. Once a report is in the user's queue, offline sending and retry work as for other reports. Use `furnish health-check` to run a due check once without the desktop.

Loki, in the endpoint's reports add-on, makes labels of `furnish.event` and `furnish.outcome` and files values other than these under `other`, because a client could otherwise create so many streams that Loki stops taking reports.

Reports about the software users install are personal data, and in Germany a works council has a say before they are collected (§ 87 (1) 6 BetrVG). `errors` without host names collects the least that helps fix broken apps. To send reports without user names, remove the line that sets `X-Furnish-User` from the proxy's configuration.

## Machine identity

Set `"reportingDeviceId": "fleet-0042"` at the top level of [device policy](policies.md) to use one opaque inventory identifier across users. Deploy the same value to every session. Use 1–128 ASCII letters, digits, dots, underscores or hyphens, beginning with a letter or digit. Choose a unique, nonpersonal value. User settings and endpoint defaults cannot override it. Missing or invalid values use the existing random per-user ID. Removing policy restores that ID.

The client records the current ID when it queues each event, including service-backed operations. Changing policy affects future events only. Queued reports retain their original ID. Endpoint scoping, authenticated user attribution, hostname privacy, offline retry and reporting level still apply. A shared ID enables cross-session correlation, which can affect privacy. It provides no cryptographic device authentication. No hardware identifiers or new credentials are collected.
