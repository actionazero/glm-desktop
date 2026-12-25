import {
  Cable,
  Cpu,
  Database,
  Download,
  FileText,
  HardDrive,
  Image as ImageIcon,
  Import,
  Info,
  Keyboard,
  Mic,
  Palette,
  Plug,
  Puzzle,
  Rocket,
  ScrollText,
  Server,
  Settings2,
  Shield,
} from "lucide-react";
import type { MessageKey } from "../../i18n";

export type SettingsMap = Record<string, string>;

export interface DbStats {
  databaseBytes: number;
  sessions: number;
  messages: number;
  attachments: number;
  memories: number;
  dataDir: string;
}

export const SECTIONS: Array<{ id: string; key: MessageKey; icon: typeof Settings2 }> = [
  { id: "general", key: "settings.section.general", icon: Settings2 },
  { id: "appearance", key: "settings.section.appearance", icon: Palette },
  { id: "providers", key: "settings.section.providers", icon: Cpu },
  { id: "voice", key: "settings.section.voice", icon: Mic },
  { id: "computer", key: "settings.section.computer", icon: Cpu },
  { id: "memory", key: "settings.section.memory", icon: Database },
  { id: "documents", key: "settings.section.documents", icon: FileText },
  { id: "images", key: "settings.section.images", icon: ImageIcon },
  { id: "server", key: "settings.section.server", icon: Server },
  { id: "import", key: "settings.section.import", icon: Import },
  { id: "privacy", key: "settings.section.privacy", icon: Shield },
  { id: "audit", key: "settings.section.audit", icon: ScrollText },
  { id: "integrations", key: "settings.section.integrations", icon: Plug },
  { id: "plugins", key: "settings.section.plugins", icon: Puzzle },
  { id: "fleet", key: "settings.section.fleet", icon: Rocket },
  { id: "connections", key: "settings.section.connections", icon: Cable },
  { id: "shortcuts", key: "settings.section.shortcuts", icon: Keyboard },
  { id: "updates", key: "settings.section.updates", icon: Download },
  { id: "data", key: "settings.section.data", icon: HardDrive },
  { id: "about", key: "settings.section.about", icon: Info },
];
