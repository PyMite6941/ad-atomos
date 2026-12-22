/** Static export: plain files, no server. Security headers are in vercel.json. */
const nextConfig = {
  output: "export",
  reactStrictMode: true,
  poweredByHeader: false,
};

export default nextConfig;
