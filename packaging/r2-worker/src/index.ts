interface Env {
  REPO_BUCKET: {
    get(key: string): Promise<{
      body: ReadableStream | null;
      size: number;
      httpEtag: string;
    } | null>;
  };
  GITHUB_RELEASE_BASE: string;
  R2_CIRCUIT_OPEN?: string;
  MAX_OBJECT_BYTES?: string;
  MAX_ISOLATE_READS_PER_MIN?: string;
}

const DEFAULT_MAX_BYTES = 262_144_000; // 250 MiB
const DEFAULT_MAX_READS_PER_MIN = 5_000;

let windowStartMs = Date.now();
let isolateReads = 0;

function redirectToGitHub(env: Env, key: string, reason: string): Response {
  const parts = key.split("/").filter(Boolean);
  const arch = parts[0] === "x86_64" || parts[0] === "aarch64" ? parts[0] : "x86_64";
  const file = parts.length > 1 ? parts.slice(1).join("/") : parts[0] ?? "";
  const target = `${env.GITHUB_RELEASE_BASE}/repo-${arch}/${file}`;
  return new Response(null, {
    status: 302,
    headers: {
      Location: target,
      "X-Atrium-Fallback": reason,
      "Cache-Control": "no-store",
    },
  });
}

function cacheHeaderForKey(key: string): string {
  if (key.endsWith(".pkg.tar.zst") || key.endsWith(".sig")) {
    return "public, max-age=31536000, immutable";
  }
  return "public, max-age=300";
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response("Method Not Allowed", { status: 405 });
    }

    const url = new URL(request.url);
    const key = url.pathname.replace(/^\/+/, "");
    if (!key) {
      return new Response("Atrium TVOS Package Mirror", { status: 200 });
    }

    // Never serve ISOs through R2 — redirect straight to GitHub Releases.
    if (key.endsWith(".iso")) {
      return redirectToGitHub(env, key, "iso-github-only");
    }

    // Hard kill-switch circuit breaker.
    if (env.R2_CIRCUIT_OPEN === "true") {
      return redirectToGitHub(env, key, "circuit-open");
    }

    // Edge isolate safety valve to prevent runaway Class B op spikes.
    const now = Date.now();
    if (now - windowStartMs >= 60_000) {
      windowStartMs = now;
      isolateReads = 0;
    }
    const maxReads = Number(env.MAX_ISOLATE_READS_PER_MIN ?? DEFAULT_MAX_READS_PER_MIN);
    if (isolateReads >= maxReads) {
      return redirectToGitHub(env, key, "rate-limit-fallback");
    }
    isolateReads += 1;

    // Serve from Cloudflare CDN edge cache first to save R2 Class B operations.
    const cache = caches.default;
    const cached = await cache.match(request);
    if (cached) {
      return cached;
    }

    const obj = await env.REPO_BUCKET.get(key);
    const maxBytes = Number(env.MAX_OBJECT_BYTES ?? DEFAULT_MAX_BYTES);
    if (!obj || obj.size > maxBytes) {
      return redirectToGitHub(env, key, obj ? "size-limit-fallback" : "miss-fallback");
    }

    const headers = new Headers();
    headers.set("ETag", obj.httpEtag);
    headers.set("Cache-Control", cacheHeaderForKey(key));
    headers.set("X-Atrium-Origin", "r2-guarded");
    const response = new Response(request.method === "HEAD" ? null : obj.body, {
      status: 200,
      headers,
    });
    if (request.method === "GET") {
      await cache.put(request, response.clone());
    }
    return response;
  },
};
