// Bundles src/index.tsx into dist/index.js as an ES module for Decky API v1.
// React, react-dom, and @decky/ui come from Steam's globals (SP_REACT, SP_REACTDOM, DFL),
// and @decky/manifest resolves to plugin.json. CSS imports resolve to raw text strings.
import { build, context } from "esbuild";
import { readFileSync } from "node:fs";

const manifest = readFileSync("plugin.json", "utf8");
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const globals = { react: "SP_REACT", "react-dom": "SP_REACTDOM", "@decky/ui": "DFL" };
const watch = process.argv.includes("--watch");

const options = {
  entryPoints: ["src/index.tsx"],
  outfile: "dist/index.js",
  bundle: true,
  format: "esm",
  target: "es2020",
  loader: { ".css": "text" },
  sourcemap: watch && "inline",
  define: { "process.env.NODE_ENV": '"production"', __PLUGIN_VERSION__: JSON.stringify(version) },
  logLevel: "warning",
  plugins: [
    {
      name: "decky-globals",
      setup(b) {
        b.onResolve({ filter: /^(react|react-dom|@decky\/ui|@decky\/manifest)$/ }, ({ path }) => ({
          path,
          namespace: "decky",
        }));
        b.onLoad({ filter: /.*/, namespace: "decky" }, ({ path }) =>
          path === "@decky/manifest"
            ? { contents: manifest, loader: "json" }
            : { contents: `module.exports = window.${globals[path]};`, loader: "js" },
        );
      },
    },
  ],
};

if (watch) {
  await (await context(options)).watch();
} else {
  await build(options);
}
