# Pure source classification for the Onix Core Kache integration.
let
  immutableRevisionLength = 40;
  releaseMode = "release";
  developmentMode = "development";
  gitSourceKind = "git";
  pathSourceKind = "path";

  hasExactRevision =
    revision:
    builtins.isString revision
    && builtins.stringLength revision == immutableRevisionLength
    && builtins.match "[0-9a-f]+" revision != null;

  expectedGitRef = source: "git+${source.remote}?rev=${source.revision}&shallow=1";

  classify =
    {
      source ? null,
      mode ? releaseMode,
    }:
    let
      present = source != null;
      kind = if present && source ? kind then source.kind else null;
      ref = if present && source ? ref then source.ref else null;
      remote = if present && source ? remote then source.remote else null;
      revision = if present && source ? revision then source.revision else null;
      exactGitRef =
        present
        && kind == gitSourceKind
        && builtins.isString remote
        && hasExactRevision revision
        && ref == expectedGitRef source;
      explicitDevelopmentPath =
        present
        && mode == developmentMode
        && kind == pathSourceKind
        && builtins.isString ref
        && builtins.match "path:/.*" ref != null;
      releaseAllowed = mode == releaseMode && exactGitRef;
      developmentAllowed = explicitDevelopmentPath;
    in
    {
      inherit
        developmentAllowed
        exactGitRef
        kind
        mode
        present
        ref
        releaseAllowed
        remote
        revision
        ;
      allowed = releaseAllowed || developmentAllowed;
    };

  requireAllowed =
    request:
    let
      result = classify request;
    in
    if result.allowed then
      result
    else
      throw "Onix Core source must be an exact git+https revision for release use or an explicit path in development mode";
in
{
  inherit
    classify
    developmentMode
    gitSourceKind
    pathSourceKind
    releaseMode
    requireAllowed
    ;
}
