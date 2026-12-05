# Build context: the repository root (pnpm workspace).
FROM node:22-alpine AS build
RUN corepack enable
WORKDIR /repo
COPY package.json pnpm-workspace.yaml pnpm-lock.yaml ./
COPY apps/web/package.json apps/web/
RUN pnpm install --frozen-lockfile --filter @grammish/web
COPY apps/web apps/web
# NEXT_PUBLIC_* values are inlined into the browser bundle at build time.
ARG NEXT_PUBLIC_API_URL=http://localhost:8787
ARG NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL=https://github.com/pefelippe/grammish/releases/latest/download/Grammish-Setup-x64.exe
ARG NEXT_PUBLIC_DOWNLOAD_MAC_URL=
ENV NEXT_PUBLIC_API_URL=$NEXT_PUBLIC_API_URL \
    NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL=$NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL \
    NEXT_PUBLIC_DOWNLOAD_MAC_URL=$NEXT_PUBLIC_DOWNLOAD_MAC_URL \
    NEXT_TELEMETRY_DISABLED=1
RUN pnpm --filter @grammish/web build

FROM node:22-alpine
WORKDIR /app
ENV NODE_ENV=production PORT=3000 HOSTNAME=0.0.0.0 NEXT_TELEMETRY_DISABLED=1
COPY --from=build /repo/apps/web/.next/standalone ./
COPY --from=build /repo/apps/web/.next/static ./apps/web/.next/static
USER node
EXPOSE 3000
CMD ["node", "apps/web/server.js"]
