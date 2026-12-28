import type { ReactNode } from "react";
import {
  CalendarDays,
  FileText,
  Gamepad2,
  GitBranch,
  Grid3x3,
  Hash,
  Inbox,
  Mail,
  MailCheck,
  MessageCircle,
  Rss,
  Send,
} from "lucide-react";

/** Icône lucide d'un connecteur (carte, flux et badge de source chat). */
export function ConnectorIcon({ id, size = 13 }: { id: string; size?: number }): ReactNode {
  switch (id) {
    case "telegram":
      return <Send size={size} strokeWidth={1.7} />;
    case "whatsapp":
      return <MessageCircle size={size} strokeWidth={1.7} />;
    case "discord":
      return <Gamepad2 size={size} strokeWidth={1.7} />;
    case "matrix":
      return <Grid3x3 size={size} strokeWidth={1.7} />;
    case "gmail":
      return <Mail size={size} strokeWidth={1.7} />;
    case "google-calendar":
      return <CalendarDays size={size} strokeWidth={1.7} />;
    case "imap":
      return <Inbox size={size} strokeWidth={1.7} />;
    case "outlook":
      return <MailCheck size={size} strokeWidth={1.7} />;
    case "notion":
      return <FileText size={size} strokeWidth={1.7} />;
    case "github":
      return <GitBranch size={size} strokeWidth={1.7} />;
    case "slack":
      return <Hash size={size} strokeWidth={1.7} />;
    case "forgejo":
    case "gitlab":
      return <GitBranch size={size} strokeWidth={1.7} />;
    case "linear":
      return <FileText size={size} strokeWidth={1.7} />;
    case "nextcloud":
      return <FileText size={size} strokeWidth={1.7} />;
    case "rss":
      return <Rss size={size} strokeWidth={1.7} />;
    default:
      return <Send size={size} strokeWidth={1.7} />;
  }
}
