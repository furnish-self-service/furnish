# Furnish endpoint with Caddy

Use Caddy (`caddy:2.11.9-alpine`) for automatic TLS certificate renewal. Set `FURNISH_TLS` to an email address for Let’s Encrypt or to `/certs/tls.crt /certs/tls.key` to supply your own certificate. Caddy delegates token checks to oauth2-proxy.

Complete the [shared endpoint setup](https://furnish-self-service.github.io/docs/alpha/endpoint.html) before starting the proxy.

## Start

In `packaging/endpoint/`:

```sh
docker compose -f docker-compose.yml -f caddy/compose.yml up -d
```

For a Let's Encrypt certificate, ports 80 and 443 must be reachable from the internet.

## Add a collection

1. Create a deploy token (`read_repository`) in the GitLab project.
2. Add a line to the site block in `caddy/Caddyfile` with the public name, the GitLab repository
   path and the name of the credentials variable:

   ```
   import collection apps /it/apps.git APPS_GITLAB_AUTH
   ```

3. Add `APPS_GITLAB_AUTH: ${APPS_GITLAB_AUTH:?set APPS_GITLAB_AUTH}` to the `proxy` service's
   `environment` in `caddy/compose.yml` and the value to `.env`.
4. Add `{"name": "apps", "url": "https://furnish.myorg.tld/git/apps.git"}` to `collections` in
   `furnish.json`.
5. Run the `up -d` command again.

## Limits

Caddy has no rate limit without a plugin, and the official image has none, so this variant
doesn't limit how many Git requests a user makes. The other four proxies allow 2 a second on
average, in bursts of up to 60. If you need a limit with Caddy, build an image with
[caddy-ratelimit](https://github.com/mholt/caddy-ratelimit) or put a limit in front of it.

If GitLab uses a certificate from a private CA, mount the CA into the container and add
`transport http { tls_trust_pool file /path/ca.pem }` to the `reverse_proxy` block.
