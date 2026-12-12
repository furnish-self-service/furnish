# Import this function with the reviewed inputs from the workstation flake.
{ furnish, packageSource, catalog, signingKey }:
{ ... }:
{
  imports = [ furnish.nixosModules.default ];
  users.groups.furnish-users = { };
  nix.settings.experimental-features = [ "nix-command" "flakes" ];
  services.furnish = {
    enable = true;
    service.enable = true;
    policy = {
      service.allowedGroup = "furnish-users";
      collections = {
        preset = [{ name = "org"; url = catalog; }];
        usersCanAdd = false;
        trustedKeys = [ signingKey ];
      };
      settings.selfUpdate = { value = "off"; locked = true; };
      nix = {
        deployment = "profile-only";
        source = "path:${packageSource}";
        strict = true;
      };
    };
  };
}
