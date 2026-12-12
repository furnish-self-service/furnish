# A second complete, prebuilt NixOS generation, activated by an external driver.
{ pkgs, furnish }:
let
  # A tiny flake with no registry or network inputs. Keep the builder and coreutils
  # in its closure, including in the VM's sandbox. Same version, different payload.
  source = label: pkgs.writeTextDir "flake.nix" ''
    {
      outputs = { self }: {
        packages.x86_64-linux.greeting = derivation {
          name = "greeting-1.0";
          version = "1.0";
          system = "x86_64-linux";
          builder = builtins.appendContext "${pkgs.bash}/bin/bash" { "${pkgs.bash}".path = true; };
          args = [ "-c" (builtins.appendContext ${"''"}
            ${pkgs.coreutils}/bin/mkdir -p "$out/bin"
            echo '#!${pkgs.bash}/bin/bash' > "$out/bin/greeting"
            echo 'echo ${label}' >> "$out/bin/greeting"
            ${pkgs.coreutils}/bin/chmod +x "$out/bin/greeting"
          ${"''"} { "${pkgs.coreutils}".path = true; }) ];
        };
      };
    }
  '';
  app = type: properties: pkgs.writeText "app.json" (builtins.toJSON {
    resources = [{ inherit type properties; name = "step"; }];
  });
  package = name: app "Furnish/Package" { inherit name; packageManager = "nix"; };
  barrier = app "Furnish/Command" {
    test.command = [ "test" "-f" "/run/completed" ];
    set = [ "sh" "-c" "touch /run/entered && read answer < /run/release && touch /run/completed" ];
    remove = [ "rm" "-f" "/run/completed" ];
  };
in pkgs.testers.runNixOSTest {
  name = "furnish-nixos-managed";
  nodes.machine = { lib, ... }: {
    imports = [ (import ../docs/examples/managed-nixos.nix {
      inherit furnish;
      packageSource = source "before";
      catalog = "/srv/org";
      signingKey = "fixture";
    }) ];
    users.users.alice = { isNormalUser = true; extraGroups = [ "furnish-users" ]; };
    environment.systemPackages = [ pkgs.git pkgs.hello ];
    nix.settings.substituters = lib.mkForce [ ];
    services.furnish.nix.configuration = "/etc/fleet";
    # Local, root-only test repositories. Signed commits are tested in service.sh.
    services.furnish.policy.collections = {
      trustedKeys = lib.mkForce [ ];
      preset = lib.mkAfter [{ name = "old"; url = "/srv/old"; }];
    };
    specialisation.next.configuration.services.furnish.policy = {
      nix.source = lib.mkForce "path:${source "after"}";
      collections.preset = lib.mkForce [{ name = "org"; url = "/srv/org"; }];
    };
    virtualisation.memorySize = 3072;
  };
  testScript = ''
    import json
    import shlex

    def alice(cmd):
        return machine.succeed("su - alice -c " + shlex.quote(cmd)).strip()

    def refused(key, expected):
        request = json.dumps({"install": {"app": key, "values": {}}})
        reply = alice(f"echo {shlex.quote(request)} | ${pkgs.socat}/bin/socat -t 30 - UNIX-CONNECT:/run/furnish.sock")
        error = json.loads(reply.splitlines()[-1])["error"]
        assert expected in error, error

    profile = "/nix/var/nix/profiles/system"
    def generation():
        return machine.succeed("readlink -f " + profile).strip()

    def activate(target):
        machine.succeed(f"nix-env -p {profile} --set {target}", f"{target}/bin/switch-to-configuration test")
        assert generation() == target
        machine.succeed("sha256sum -c /run/baseline")

    def ready():
        machine.wait_until_succeeds("systemctl is-active furnish && test -S /run/furnish.sock && su - alice -c 'furnish list'")

    machine.wait_for_unit("furnish.service")
    machine.succeed(
        "mkdir -p /srv/{org,old}/apps /etc/fleet",
        "cp ${package "greeting"} /srv/org/apps/greeting.dsc.yaml",
        "cp ${package "hello"} /srv/org/apps/external.dsc.yaml",
        "cp ${barrier} /srv/old/apps/barrier.dsc.yaml",
        "cp ${app "Furnish/NixOS" { name = "unsafe"; packages = [ "hello" ]; }} /srv/org/apps/declare.dsc.yaml",
        "for dir in /srv/org /srv/old; do git -C $dir init -q && git -C $dir add -A && git -C $dir -c user.email=t@t -c user.name=t commit -qm apps || exit 1; done",
        "echo 'inputs.furnish.inputs.apps.url = \"path:/var/lib/furnish/apps\";' > /etc/fleet/flake.nix",
        "echo '{}' > /etc/fleet/flake.lock",
        "sha256sum /etc/fleet/flake.lock /var/lib/furnish/apps/apps.json > /run/baseline",
        "mkfifo /run/release",
    )
    first = machine.succeed("readlink -f /run/current-system").strip()
    second = machine.succeed(f"readlink -f {first}/specialisation/next").strip()
    machine.succeed(f"nix-env -p {profile} --set {first}")
    # Stage both approved closures before the workstation changes generation.
    # Keep them rooted outside the profile so upgrades and rollback run offline.
    machine.succeed(
        "nix build --offline --no-use-registries --out-link /run/approved-before path:${source "before"}#greeting",
        "nix build --offline --no-use-registries --out-link /run/approved-after path:${source "after"}#greeting",
    )
    assert "profile install" in alice("furnish install greeting --dry-run")
    alice("furnish install greeting")
    assert alice("greeting") == "before"
    assert generation() == first
    machine.fail("su - alice -c 'furnish install declare'", "su - alice -c 'furnish uninstall external'")
    machine.succeed("hello", "sha256sum -c /run/baseline")
    refused("org/declare", "profile-only")

    # The running, authorized command may finish. The restart waits for its reply.
    # Give the transient unit the driver shell’s NixOS paths for su and touch.
    machine.succeed("systemd-run --unit=overlap --setenv=PATH /bin/sh -c 'su - alice -c \"furnish install old/barrier\" && touch /run/answered'")
    machine.wait_for_file("/run/entered", timeout=60)
    old = machine.succeed("systemctl show -p InvocationID --value furnish").strip()
    activate(second)
    machine.succeed("echo release >/run/release")
    machine.wait_for_file("/run/answered", timeout=60)
    machine.wait_until_succeeds(f"test $(systemctl show -p InvocationID --value furnish) != {old}")
    ready()
    refused("old/barrier", "no app named")
    refused("org/declare", "profile-only")
    assert alice("greeting") == "before"
    alice("furnish install greeting")
    assert alice("greeting") == "after"
    assert generation() == second
    machine.succeed("sha256sum -c /run/baseline", "cp /var/lib/furnish/installed.json /run/receipts")
    machine.fail("su - alice -c 'furnish install declare'")
    machine.succeed("cmp /run/receipts /var/lib/furnish/installed.json")
    old = machine.succeed("systemctl show -p InvocationID --value furnish").strip()
    activate(first)
    machine.wait_until_succeeds(f"test $(systemctl show -p InvocationID --value furnish) != {old}")
    ready()
    assert alice("greeting") == "after"
    alice("furnish uninstall greeting")
    machine.fail("su - alice -c greeting")
    machine.succeed("hello", "sha256sum -c /run/baseline", "systemctl is-active furnish")
    assert generation() == first
  '';
}
