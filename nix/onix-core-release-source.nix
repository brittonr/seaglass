# Reviewed immutable Onix Core source for Seaglass release Kache evaluation.
let
  remote = "https://github.com/onixcomputer/onix-core.git";
  revision = "ae895854eb049ff152d3f1b96cb90a5fa45c3ec6";
in
{
  kind = "git";
  inherit remote revision;
  ref = "git+${remote}?rev=${revision}&shallow=1";
}
