#!/usr/bin/env bash
# The package writes American English: a British spelling in its code, its English docs or its pages is a slip. The
# changelog keeps its published entries as they were, so it isn't read. `labelled` stays as a deprecated alias of
# `labeled`, with its test, until the next breaking release.
set -euo pipefail

root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
british='\b\w*(recognis|organis|authoris|normalis|serialis|initialis|colour|behaviour|favour|neighbour|licence|centre|catalogue)\w*|\b(cancell|labell)(ed|ing)\b'
deprecated='^src/entry\.rs:[0-9]+:    pub fn labelled\(|^tests/audit/recording\.rs:[0-9]+:.*\.labelled\("CRM"\)'

if git -C "$root" grep -n -i -E "$british" -- src tests README.md Cargo.toml resources/js \
    ':!resources/js/tests/i18n.test.ts' ':!resources/js/**/i18n.test.ts' | grep -v -E "$deprecated"; then
    echo "British spelling above; write it the American way." >&2
    exit 1
fi
