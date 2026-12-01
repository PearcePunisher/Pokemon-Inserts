// Vercel Serverless Function proxy for Limitless TCG pages & card scans.
// Required because browsers block direct cross-origin fetches to limitlesstcg.com (CORS).

const ALLOWED_HOSTS = new Set([
  "limitlesstcg.com",
  "www.limitlesstcg.com",
  "limitlesstcg.nyc3.cdn.digitaloceanspaces.com",
  "limitlesstcg.nyc3.digitaloceanspaces.com",
]);

export default async function handler(req, res) {
  const raw = req.query?.url;
  if (!raw || typeof raw !== "string") {
    return res.status(400).json({ error: "Missing ?url= parameter" });
  }

  let target;
  try {
    target = new URL(raw);
  } catch {
    return res.status(400).json({ error: "Invalid URL" });
  }

  if (target.protocol !== "https:" || !ALLOWED_HOSTS.has(target.hostname)) {
    return res.status(403).json({ error: "Host not allowed" });
  }

  try {
    const upstream = await fetch(target.toString(), {
      headers: {
        "User-Agent": "Mozilla/5.0 (compatible; PokemonInserts/0.5)",
      },
    });
    if (!upstream.ok) {
      return res.status(upstream.status).send(await upstream.text());
    }

    const contentType = upstream.headers.get("content-type") || "application/octet-stream";
    const buf = Buffer.from(await upstream.arrayBuffer());

    res.setHeader("Content-Type", contentType);
    res.setHeader("Access-Control-Allow-Origin", "*");
    res.setHeader("Cache-Control", "public, s-maxage=3600, stale-while-revalidate=86400");
    return res.status(200).send(buf);
  } catch (err) {
    return res.status(502).json({ error: "Upstream fetch failed", detail: String(err) });
  }
}
