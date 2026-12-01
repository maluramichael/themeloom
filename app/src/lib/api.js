// Every backend call goes through `call(cmd, args)`. Inside Tauri it uses the
// `call` command, in a plain browser it talks to the dev server
// (`cargo run --bin themeloom-devserver`), which runs the same Rust code.

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const DEV_URL = import.meta.env?.VITE_DEVSERVER || "http://127.0.0.1:5175/call";

let transport = null;

/** Replace the transport (tests). `fn(cmd, args) => Promise<value>` */
export function setTransport(fn) {
  transport = fn;
}

export async function call(cmd, args = {}) {
  if (transport) return transport(cmd, args);
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke("call", { cmd, args });
  }
  const res = await fetch(DEV_URL, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ cmd, args }),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const body = await res.json();
  if ("err" in body) throw new Error(body.err);
  return body.ok;
}
