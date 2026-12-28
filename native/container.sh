#!/bin/sh
set -eu
export MINDSTACK_ROOT="${MINDSTACK_ROOT:-/app/native}"
export MINDSTACK_BIND="0.0.0.0:${PORT:-8080}"
if [ "${VERCEL:-}" = 1 ]; then
    export MINDSTACK_EDGE=vercel
    export MINDSTACK_DATABASE_URL="${MINDSTACK_DATABASE_URL:-${DATABASE_URL:?Missing database configuration}}"
    # Previews can exercise public routes, never grant account writes by default.
    if [ "${VERCEL_ENV:-}" = production ]; then
        export MINDSTACK_ORIGIN="${MINDSTACK_ORIGIN:-https://www.zshengzong.top}"
        export MINDSTACK_ACCOUNT_DATABASE_URL="${MINDSTACK_ACCOUNT_DATABASE_URL:-${DATABASE_URL:?}}"
        export MINDSTACK_LIKES_DATABASE_URL="${MINDSTACK_LIKES_DATABASE_URL:-${DATABASE_URL:?}}"
        export AUTH_RATE_LIMIT_SECRET="${AUTH_RATE_LIMIT_SECRET:-${NEXTAUTH_SECRET:?}}"
    fi
fi
exec "$MINDSTACK_ROOT/mindstack-site"
