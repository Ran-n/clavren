import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { thirdPartyLicences } from "./build/thirdPartyLicences.ts";

/** A path inside web/admin, whatever folder Vite runs from. */
const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// In development the dashboard runs on Vite's server and forwards API calls to a local Clavren
// server, so cookies stay same-origin as they are in production (where the binary serves both).
const CLAVREN_DEV_SERVER = "http://127.0.0.1:8080";

/** In development, `/`, `/apply`, `/buy` and the pages under them get the public pages, and `/admin` and
 * the pages under it the dashboard, as the server does. */
function servedPages(): Plugin {
  const isUnder = (page: string, path: string) => path === page || path.startsWith(`${page}/`);
  return {
    name: "served-pages",
    configureServer(server) {
      server.middlewares.use((request, _response, next) => {
        const path = request.url?.split(/[?#]/)[0] ?? "";
        if (path === "/" || ["/apply", "/buy"].some((page) => isUnder(page, path))) request.url = "/apply.html";
        else if (isUnder("/admin", path)) request.url = "/index.html";
        next();
      });
    },
  };
}

// The served pages live in pages/, apart from the project's own files, and are built to the top
// of dist/ as before. `/src/...` in them still names web/admin/src.
export default defineConfig({
  root: here("./pages"),
  publicDir: here("./public"),
  envDir: here("."),
  plugins: [react(), servedPages(), thirdPartyLicences(here("."))],
  resolve: { alias: [{ find: /^\/src\//, replacement: `${here("./src")}/` }] },
  build: {
    outDir: here("./dist"),
    emptyOutDir: true,
    // the dashboard, and the public pages
    rollupOptions: { input: { index: here("./pages/index.html"), apply: here("./pages/apply.html") } },
  },
  server: {
    fs: { allow: [here(".")] },
    proxy: {
      "/api": CLAVREN_DEV_SERVER,
      "/health": CLAVREN_DEV_SERVER,
    },
  },
});
