// Passerelle WhatsApp locale pour GLM Desktop.
// Protocole : JSON Lines sur stdin/stdout. Aucun webhook, aucun port exposé.
// Dépendances optionnelles : npm install @whiskeysockets/baileys qrcode
import { createInterface } from "node:readline";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const authDir = process.env.GLM_WHATSAPP_AUTH || join(here, "whatsapp-auth");

function emit(payload) {
  process.stdout.write(`${JSON.stringify(payload)}\n`);
}

let sock = null;
const chats = new Map();
const recent = [];

async function main() {
  let baileys;
  let qrcode;
  try {
    baileys = await import("@whiskeysockets/baileys");
    qrcode = await import("qrcode");
  } catch (error) {
    emit({
      type: "status",
      status: "error",
      message:
        "Dépendances WhatsApp absentes. Exécutez : npm install @whiskeysockets/baileys qrcode && npm install --prefix " +
        here +
        " @whiskeysockets/baileys qrcode",
    });
    return;
  }
  const makeWASocket = baileys.default;
  const { useMultiFileAuthState, DisconnectReason } = baileys;
  const { state, saveCreds } = await useMultiFileAuthState(authDir);
  sock = makeWASocket({ auth: state, printQRInTerminal: false, markOnlineOnConnect: false });
  sock.ev.on("creds.update", saveCreds);
  sock.ev.on("connection.update", async (update) => {
    if (update.qr) {
      let data = update.qr;
      try {
        data = await qrcode.toDataURL(update.qr);
      } catch {
        // QR brut si qrcode est absent
      }
      emit({ type: "qr", qr: data });
    }
    if (update.connection === "open") {
      emit({ type: "status", status: "connected" });
    }
    if (update.connection === "close") {
      emit({ type: "status", status: "disconnected" });
    }
  });
  sock.ev.on("chats.set", ({ chats: list }) => {
    for (const chat of list) chats.set(chat.id, chat.name || chat.id);
  });
  sock.ev.on("messages.upsert", ({ messages }) => {
    for (const message of messages) {
      const text =
        message.message?.conversation ||
        message.message?.extendedTextMessage?.text ||
        "";
      recent.unshift({
        chat: message.key.remoteJid,
        from: message.key.participant || message.key.remoteJid,
        text,
        timestamp: Number(message.messageTimestamp || 0),
      });
      if (recent.length > 100) recent.pop();
    }
  });
}

function result(id, ok, payload) {
  emit({ type: "result", id, ok, ...payload });
}

const rl = createInterface({ input: process.stdin });
rl.on("line", async (line) => {
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    return;
  }
  const { id, capability, args = {} } = request;
  try {
    if (capability === "list_channels") {
      const list = [...chats.entries()].map(([jid, name]) => ({ id: jid, name }));
      result(id, true, { data: JSON.stringify(list) });
    } else if (capability === "read_messages") {
      const channel = args.channel;
      const list = recent.filter((item) => !channel || item.chat === channel).slice(0, args.limit || 10);
      result(id, true, { data: JSON.stringify(list) });
    } else if (capability === "send_message") {
      await sock.sendMessage(args.channel, { text: args.text || "" });
      result(id, true, { data: "Message WhatsApp envoyé." });
    } else {
      result(id, false, { message: `Capacité inconnue : ${capability}` });
    }
  } catch (error) {
    result(id, false, { message: String(error) });
  }
});

process.on("SIGTERM", async () => {
  if (sock) await sock.end(undefined);
  process.exit(0);
});

main().catch((error) => {
  emit({ type: "status", status: "error", message: String(error) });
});
