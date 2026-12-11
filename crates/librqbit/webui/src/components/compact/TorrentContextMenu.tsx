import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { FaCog, FaCopy, FaPause, FaPlay, FaTrash } from "react-icons/fa";
import {
  ErrorDetails,
  STATE_ERROR,
  STATE_LIVE,
  STATE_PAUSED,
  TorrentListItem,
} from "../../api-types";
import { APIContext } from "../../context";
import { useErrorStore } from "../../stores/errorStore";
import { useTorrentStore } from "../../stores/torrentStore";
import { useUIStore } from "../../stores/uiStore";

interface TorrentContextMenuProps {
  x: number;
  y: number;
  torrents: TorrentListItem[];
  onClose: () => void;
  onRequestDelete: (torrents: Pick<TorrentListItem, "id" | "name">[]) => void;
}

export const TorrentContextMenu: React.FC<TorrentContextMenuProps> = ({
  x,
  y,
  torrents,
  onClose,
  onRequestDelete,
}) => {
  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });

  const API = useContext(APIContext);
  const refreshTorrents = useTorrentStore((state) => state.refreshTorrents);
  const setCloseableError = useErrorStore((state) => state.setCloseableError);
  const openDetailsModal = useUIStore((state) => state.openDetailsModal);

  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const margin = 8;
    const left = Math.min(x, window.innerWidth - rect.width - margin);
    const top = Math.min(y, window.innerHeight - rect.height - margin);
    setPos({ left: Math.max(margin, left), top: Math.max(margin, top) });
  }, [x, y]);

  useEffect(() => {
    const handleMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    const handleDismiss = () => onClose();

    window.addEventListener("mousedown", handleMouseDown);
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("scroll", handleDismiss, true);
    window.addEventListener("resize", handleDismiss);
    return () => {
      window.removeEventListener("mousedown", handleMouseDown);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("scroll", handleDismiss, true);
      window.removeEventListener("resize", handleDismiss);
    };
  }, [onClose]);

  if (torrents.length === 0) return null;

  const single = torrents.length === 1 ? torrents[0] : null;
  const canStart = torrents.some(
    (t) => t.stats?.state === STATE_PAUSED || t.stats?.state === STATE_ERROR,
  );
  const canPause = torrents.some((t) => t.stats?.state === STATE_LIVE);

  const runAction = async (
    action: (id: number) => Promise<void>,
    skipState: string,
    errorLabel: string,
  ) => {
    onClose();
    for (const t of torrents) {
      if (t.stats?.state === skipState) continue;
      try {
        await action(t.id);
        refreshTorrents();
      } catch (e) {
        setCloseableError({
          text: `Error ${errorLabel} torrent id=${t.id}`,
          details: e as ErrorDetails,
        });
      }
    }
  };

  const itemClass =
    "w-full flex items-center gap-2.5 px-3 py-1.5 text-sm text-left hover:bg-surface-raised transition-colors cursor-pointer";

  return (
    <div
      ref={menuRef}
      style={{ left: pos.left, top: pos.top }}
      onContextMenu={(e) => e.preventDefault()}
      className="fixed z-50 min-w-44 py-1 rounded-md border border-divider bg-surface shadow-lg text-primary"
    >
      {canStart && (
        <button
          type="button"
          className={itemClass}
          onClick={() => runAction((id) => API.start(id), STATE_LIVE, "starting")}
        >
          <FaPlay className="w-3.5 h-3.5 text-green-600" />
          <span>Resume</span>
        </button>
      )}
      {canPause && (
        <button
          type="button"
          className={itemClass}
          onClick={() => runAction((id) => API.pause(id), STATE_PAUSED, "pausing")}
        >
          <FaPause className="w-3.5 h-3.5 text-amber-500" />
          <span>Pause</span>
        </button>
      )}
      {single && (
        <button
          type="button"
          className={itemClass}
          onClick={() => {
            onClose();
            openDetailsModal(single.id);
          }}
        >
          <FaCog className="w-3.5 h-3.5 text-secondary" />
          <span>Details / Files</span>
        </button>
      )}
      {single && (
        <button
          type="button"
          className={itemClass}
          onClick={() => {
            navigator.clipboard?.writeText(single.info_hash).catch(() => {});
            onClose();
          }}
        >
          <FaCopy className="w-3.5 h-3.5 text-secondary" />
          <span>Copy info hash</span>
        </button>
      )}
      <div className="my-1 border-t border-divider" />
      <button
        type="button"
        className={`${itemClass} text-error`}
        onClick={() => {
          onClose();
          onRequestDelete(torrents.map((t) => ({ id: t.id, name: t.name })));
        }}
      >
        <FaTrash className="w-3.5 h-3.5" />
        <span>
          {torrents.length > 1 ? `Delete (${torrents.length})…` : "Delete…"}
        </span>
      </button>
    </div>
  );
};
