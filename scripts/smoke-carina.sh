#!/usr/bin/env bash
# Load a built provider into the Carina CLI and drive a small configuration
# through init, validate, plan and apply.
#
#   scripts/smoke-carina.sh file <path/to/provider.wasm>
#   scripts/smoke-carina.sh github <version>    # e.g. 0.1.0 or v0.1.0, from GitHub releases
#
# Needs `carina` on PATH (or CARINA=/path/to/carina) at the Carina version
# the SDK is pinned to (Carina v0.18.0). Runs in a throwaway directory.
#
# Carina cannot pass SAKURA Cloud credentials to the provider yet, so apply
# is expected to fail with the provider's "credentials cannot be registered"
# error. That still proves Carina instantiated the component and called
# its create operation. Update the expectation once authentication lands.
set -euo pipefail

usage() {
  echo "usage: $0 file <provider.wasm> | github <version>" >&2
  exit 2
}
[[ $# -eq 2 ]] || usage
mode=$1
arg=$2
carina=${CARINA:-carina}
repo=github.com/tokuhirom/carina-provider-sakura

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

case "$mode" in
  file)
    wasm=$(cd "$(dirname "$arg")" && pwd)/$(basename "$arg")
    [[ -f "$wasm" ]] || { echo "no such file: $arg" >&2; exit 2; }
    provider="  source = 'file://$wasm'"
    ;;
  github)
    arg=${arg#v}
    provider="  source  = '$repo'
  version = '=$arg'"
    ;;
  *) usage ;;
esac

cat > "$work/main.crn" <<CRN
provider sakura {
$provider
}

let activation = sakura.security_control.Activation {
  service_principal_id = '113700000000'
}

sakura.security_control.EvaluationRule {
  evaluation_rule_id   = server_no_public_ip
  service_principal_id = activation.service_principal_id
  zones                = ['is1a', 'tk1a']
}

sakura.security_control.AutomatedAction {
  name                = 'smoke-notify'
  execution_condition = 'true'

  simple_notification = {
    service_principal_id  = activation.service_principal_id
    notification_group_id = '113700000001'
  }
}
CRN

cd "$work"
"$carina" --version

# Egress consent is keyed by the source as Carina spells it, which for a
# file:// source is a path relative to this directory. Accepting every
# source this script wrote is fine: the directory holds nothing else.
source_key=$(sed -n "s/^ *source *= *'\(.*\)'$/\1/p" main.crn)
if [[ "$mode" == file ]]; then
  source_key="file://$(python3 -c 'import os,sys; print(os.path.relpath(sys.argv[1]))' "$wasm")"
fi
CARINA_ACCEPT_EGRESS=$source_key "$carina" init

"$carina" validate
"$carina" plan | tee plan.txt
grep -q 'Plan: 3 to add, 0 to change, 0 to destroy.' plan.txt

set +e
"$carina" apply --auto-approve > apply.txt 2>&1
status=$?
set -e
cat apply.txt
if [[ $status -eq 0 ]]; then
  echo "smoke: apply unexpectedly succeeded; update this script now that authentication works" >&2
  exit 1
fi
grep -q 'SAKURA Cloud credentials cannot be registered' apply.txt
echo "smoke: OK ($mode $arg)"
