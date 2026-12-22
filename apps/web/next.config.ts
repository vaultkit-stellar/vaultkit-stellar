import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  reactStrictMode: true,
  // The end-to-end tests build into their own folder with the test wallet enabled.
  distDir: process.env.NEXT_DIST_DIR || ".next",
  poweredByHeader: false,
  // The wallets kit and the Stellar SDK run in the browser only.
  transpilePackages: ["@vaultkit-stellar/sdk"],
  async headers() {
    return [
      {
        source: "/(.*)",
        headers: [
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
          { key: "X-Frame-Options", value: "DENY" },
        ],
      },
    ];
  },
};

export default nextConfig;
