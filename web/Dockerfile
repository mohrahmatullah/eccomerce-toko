# syntax=docker/dockerfile:1
# Image web (SvelteKit, adapter-node). Konteks build: ROOT repo (web mengimpor design-system/daridanke/tokens.css di luar web/)
#   docker build -f web/Dockerfile -t daridanke-web:local --build-arg VITE_PLAY_STORE_SELLER_URL=<url> .
# VITE_* dibaca saat build (bukan runtime): ganti nilai = build ulang. Tanpa secret di image.
FROM node:22-bookworm-slim AS build
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY design-system /app/design-system
COPY web .
ARG VITE_PLAY_STORE_SELLER_URL=""
ARG VITE_VAPID_PUBLIC_KEY=""
ENV VITE_PLAY_STORE_SELLER_URL=${VITE_PLAY_STORE_SELLER_URL} VITE_VAPID_PUBLIC_KEY=${VITE_VAPID_PUBLIC_KEY}
RUN npm run build && npm prune --omit=dev

FROM node:22-bookworm-slim AS runtime
WORKDIR /app
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3000
COPY --from=build --chown=node:node /app/web/build ./build
COPY --from=build --chown=node:node /app/web/node_modules ./node_modules
COPY --from=build --chown=node:node /app/web/package.json ./package.json
USER node
EXPOSE 3000
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
  CMD ["node", "-e", "fetch('http://127.0.0.1:3000/').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"]
CMD ["node", "build"]
