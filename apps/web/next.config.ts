import type { NextConfig } from "next";

const apiUrl = process.env.STUDIO_API_URL ?? "http://127.0.0.1:8787";

/**
 * STATIC_EXPORT=1 builds the landing page alone as static files for GitHub Pages
 * (see scripts/build-pages.sh). The studio itself needs the API, so it is not exported.
 */
const staticExport = process.env.STATIC_EXPORT === "1";
const basePath = process.env.PAGES_BASE_PATH ?? "";

const nextConfig: NextConfig = staticExport
  ? {
      reactStrictMode: true,
      output: "export",
      basePath,
      trailingSlash: true,
      images: { unoptimized: true },
      env: { NEXT_PUBLIC_STATIC_SITE: "1" },
    }
  : {
      reactStrictMode: true,
      poweredByHeader: false,
      async rewrites() {
        return [{ source: "/api/v1/:path*", destination: `${apiUrl}/v1/:path*` }];
      },
    };

export default nextConfig;
