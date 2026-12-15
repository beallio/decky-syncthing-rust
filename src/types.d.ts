declare module "*.svg" {
  const content: string;
  export default content;
}

declare module "*.png" {
  const content: string;
  export default content;
}

declare module "*.jpg" {
  const content: string;
  export default content;
}

declare module '*.css';

// Set from package.json by scripts/build-frontend.mjs.
declare const __PLUGIN_VERSION__: string;
