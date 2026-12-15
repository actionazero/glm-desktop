import type { ReactNode } from "react";
import {
  BarChart3,
  BookOpen,
  Bot,
  Eye,
  FileCode2,
  FlaskConical,
  Map,
  Search,
  Server,
  ShieldCheck,
  Wrench,
} from "lucide-react";

/** Icône lucide associée au code `icon` d'un rôle de sous-agent. */
export function SubagentRoleIcon({
  icon,
  size = 12,
}: {
  icon?: string | null;
  size?: number;
}): ReactNode {
  switch (icon) {
    case "code":
      return <FileCode2 size={size} strokeWidth={1.7} />;
    case "eye":
      return <Eye size={size} strokeWidth={1.7} />;
    case "flask":
      return <FlaskConical size={size} strokeWidth={1.7} />;
    case "shield":
      return <ShieldCheck size={size} strokeWidth={1.7} />;
    case "wrench":
      return <Wrench size={size} strokeWidth={1.7} />;
    case "server":
      return <Server size={size} strokeWidth={1.7} />;
    case "book":
      return <BookOpen size={size} strokeWidth={1.7} />;
    case "chart":
      return <BarChart3 size={size} strokeWidth={1.7} />;
    case "search":
      return <Search size={size} strokeWidth={1.7} />;
    case "map":
      return <Map size={size} strokeWidth={1.7} />;
    default:
      return <Bot size={size} strokeWidth={1.7} />;
  }
}
