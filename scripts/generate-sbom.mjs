#!/usr/bin/env node
// Génère un SBOM CycloneDX 1.5 déterministe pour GLM Desktop :
// - composants Rust issus de `cargo metadata --locked` (Cargo.lock) ;
// - composants npm/pnpm issus de `pnpm list -r --json --depth Infinity` ;
// - horodatage dérivé de SOURCE_DATE_EPOCH ou du commit Git courant ;
// - numéro de série UUID v5 déterministe.
//
// Usage : node scripts/generate-sbom.mjs [--output <fichier>]

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const packageJson = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const version = packageJson.version;

function parseOutput() {
  const args = process.argv.slice(2);
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (arg === "--output" || arg === "-o") {
      const value = args[index + 1];
      if (!value) throw new Error("Valeur manquante pour --output");
      return resolve(root, value);
    }
    if (arg.startsWith("--output=")) {
      return resolve(root, arg.slice("--output=".length));
    }
  }
  return resolve(root, "release", `glm-desktop-${version}.cdx.json`);
}

function run(command, args, options = {}) {
  return execFileSync(command, args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    stdio: ["ignore", "pipe", "ignore"],
    ...options,
  });
}

function resolveTimestamp() {
  if (process.env.SOURCE_DATE_EPOCH) {
    const seconds = Number.parseInt(process.env.SOURCE_DATE_EPOCH, 10);
    if (Number.isFinite(seconds)) {
      return new Date(seconds * 1000).toISOString().replace(".000Z", "Z");
    }
  }
  try {
    const seconds = Number.parseInt(run("git", ["log", "-1", "--format=%ct"]).trim(), 10);
    if (Number.isFinite(seconds)) {
      return new Date(seconds * 1000).toISOString().replace(".000Z", "Z");
    }
  } catch {
    // Hors dépôt Git : on retombe sur l'horloge courante.
  }
  return new Date().toISOString();
}

const URL_NAMESPACE = Buffer.from("6ba7b8119dad11d180b400c04fd430c8", "hex");
function deterministicUuid(name) {
  const hash = createHash("sha1").update(URL_NAMESPACE).update(name).digest();
  hash[6] = (hash[6] & 0x0f) | 0x50;
  hash[8] = (hash[8] & 0x3f) | 0x80;
  const hex = hash.subarray(0, 16).toString("hex");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

const SPDX_ID = /^[A-Za-z0-9.+-]+$/;
function licenseEntry(raw) {
  const value = raw.trim().replace(/\s*\/\s*/g, " OR ");
  if (!value) return null;
  if (/\s(OR|AND|WITH)\s/.test(value)) {
    return { expression: value };
  }
  if (SPDX_ID.test(value)) {
    return { license: { id: value } };
  }
  return { license: { name: value } };
}

function licenseField(raw) {
  if (!raw) return null;
  const entry = licenseEntry(String(raw));
  return entry ? [entry] : null;
}

const usedRefs = new Set();
function uniqueRef(purl) {
  if (!usedRefs.has(purl)) {
    usedRefs.add(purl);
    return purl;
  }
  let suffix = 2;
  while (usedRefs.has(`${purl}#${suffix}`)) suffix += 1;
  const ref = `${purl}#${suffix}`;
  usedRefs.add(ref);
  return ref;
}

function externalReference(url) {
  if (!url || !/^https?:\/\//.test(url)) return [];
  return [{ type: "vcs", url }];
}

function metadataComponent() {
  const purl = `pkg:cargo/glm-desktop@${version}`;
  usedRefs.add(purl);
  return {
    type: "application",
    "bom-ref": purl,
    name: "GLM Desktop",
    version,
    description: "Local-first AI workspace for Linux (Tauri 2, Rust, React 19)",
    licenses: [{ license: { id: "MIT" } }],
    purl,
    externalReferences: [
      { type: "website", url: "https://actionazero.github.io/glm-desktop/" },
      { type: "vcs", url: "https://github.com/actionazero/glm-desktop" },
      {
        type: "distribution",
        url: `https://github.com/actionazero/glm-desktop/releases/tag/v${version}`,
      },
    ],
    properties: [
      { name: "glm:build:rust", value: "Cargo.lock (cargo --locked)" },
      { name: "glm:build:node", value: "pnpm-lock.yaml (pnpm --frozen-lockfile)" },
    ],
  };
}

function cargoComponents() {
  const metadata = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"]));
  const components = [];
  for (const pkg of metadata.packages) {
    if (pkg.name === "glm-desktop") continue;
    const purl = `pkg:cargo/${encodeURIComponent(pkg.name)}@${encodeURIComponent(pkg.version)}`;
    const ref = uniqueRef(purl);
    const properties = [{ name: "glm:ecosystem", value: "cargo" }];
    const isWorkspace = pkg.id.startsWith("path+file://");
    if (isWorkspace) properties.push({ name: "glm:workspace", value: "true" });
    if (pkg.source) properties.push({ name: "glm:source", value: pkg.source });
    const component = {
      type: "library",
      "bom-ref": ref,
      name: pkg.name,
      version: pkg.version,
      purl,
      properties,
    };
    const licenses = licenseField(pkg.license);
    if (licenses) component.licenses = licenses;
    const refs = externalReference(pkg.repository);
    if (refs.length > 0) component.externalReferences = refs;
    components.push(component);
  }
  return components;
}

function readPackageLicense(path) {
  if (!path || !existsSync(join(path, "package.json"))) return null;
  try {
    const manifest = JSON.parse(readFileSync(join(path, "package.json"), "utf8"));
    const raw = manifest.license;
    if (typeof raw === "string") return raw;
    if (raw && typeof raw === "object" && typeof raw.type === "string") return raw.type;
  } catch {
    // Manifeste illisible : licence simplement omise.
  }
  return null;
}

function npmPurl(name, pkgVersion) {
  if (name.startsWith("@")) {
    const [scope, pkg] = name.split("/");
    return `pkg:npm/${encodeURIComponent(scope)}/${encodeURIComponent(pkg ?? "")}@${encodeURIComponent(pkgVersion)}`;
  }
  return `pkg:npm/${encodeURIComponent(name)}@${encodeURIComponent(pkgVersion)}`;
}

function npmComponents() {
  const trees = JSON.parse(run("pnpm", ["list", "-r", "--json", "--depth", "Infinity"]));
  const packages = new Map();
  const walk = (node, devContext) => {
    if (!node || typeof node !== "object") return;
    for (const field of ["dependencies", "devDependencies", "optionalDependencies"]) {
      const entries = node[field];
      if (!entries || typeof entries !== "object") continue;
      const dev = devContext || field !== "dependencies";
      for (const [name, dependency] of Object.entries(entries)) {
        if (!dependency || typeof dependency !== "object") continue;
        const pkgVersion = dependency.version;
        if (!pkgVersion || !dependency.resolved) continue;
        if (!/^https?:\/\//.test(dependency.resolved)) continue;
        const key = `${name}@${pkgVersion}`;
        const existing = packages.get(key);
        if (existing) {
          if (!dev) existing.dev = false;
        } else {
          packages.set(key, {
            name,
            version: pkgVersion,
            resolved: dependency.resolved,
            path: dependency.path ?? null,
            dev,
          });
        }
        walk(dependency, dev);
      }
    }
  };
  for (const tree of trees) walk(tree, false);

  const components = [];
  for (const pkg of packages.values()) {
    const purl = npmPurl(pkg.name, pkg.version);
    const ref = uniqueRef(purl);
    const component = {
      type: "library",
      "bom-ref": ref,
      name: pkg.name,
      version: pkg.version,
      purl,
      externalReferences: [{ type: "distribution", url: pkg.resolved }],
      properties: [
        { name: "glm:ecosystem", value: "npm" },
        { name: "glm:dev", value: pkg.dev ? "true" : "false" },
      ],
    };
    const licenses = licenseField(readPackageLicense(pkg.path));
    if (licenses) component.licenses = licenses;
    components.push(component);
  }
  return components;
}

const output = parseOutput();
const rust = cargoComponents();
const npm = npmComponents();
const components = [...rust, ...npm].sort((a, b) => a.purl.localeCompare(b.purl));
const timestamp = resolveTimestamp();
const bom = {
  bomFormat: "CycloneDX",
  specVersion: "1.5",
  serialNumber: `urn:uuid:${deterministicUuid(`https://github.com/actionazero/glm-desktop/sbom/${version}`)}`,
  version: 1,
  metadata: {
    timestamp,
    tools: [{ vendor: "Action Azero", name: "glm-sbom", version: "1.0.0" }],
    component: metadataComponent(),
  },
  components,
};

if (components.length === 0) {
  throw new Error("SBOM vide : aucune dépendance détectée");
}
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, `${JSON.stringify(bom, null, 2)}\n`, "utf8");
console.log(
  `SBOM CycloneDX 1.5 : ${components.length} composants (${rust.length} Rust, ${npm.length} npm) -> ${output}`,
);
