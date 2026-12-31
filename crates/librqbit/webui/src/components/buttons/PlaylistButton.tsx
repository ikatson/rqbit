import { useContext } from "react";
import { FaClipboardList } from "react-icons/fa";
import { Trans } from "react-i18next";
import { APIContext } from "../../context";
import { t } from "../../i18n";
import { useErrorStore } from "../../stores/errorStore";
import { Button } from "./Button";
import { IconButton } from "./IconButton";

interface PlaylistButtonProps {
  torrentId: number;
  disabled?: boolean;
}

function usePlaylistClipboard(torrentId: number) {
  const API = useContext(APIContext);
  const setAlert = useErrorStore((state) => state.setAlert);
  const playlistUrl = API.getPlaylistUrl(torrentId);

  const copyPlaylistUrlToClipboard = async () => {
    if (!playlistUrl) {
      return;
    }
    try {
      await navigator.clipboard.writeText(playlistUrl);
    } catch {
      setAlert({
        text: t("action.copyPlaylistUrl"),
        details: {
          text: (
            <p>
              <Trans
                i18nKey="dialog.copyPlaylistHelp"
                components={{
                  playlist: <a href={playlistUrl} className="text-blue-500" />,
                }}
              />
            </p>
          ),
        },
      });
      return;
    }

    setAlert({
      text: t("dialog.copied"),
      details: {
        text: t("dialog.playlistCopied"),
      },
    });
  };

  return { playlistUrl, copyPlaylistUrlToClipboard };
}

export const PlaylistIconButton: React.FC<PlaylistButtonProps> = ({
  torrentId,
  disabled,
}) => {
  const { playlistUrl, copyPlaylistUrlToClipboard } =
    usePlaylistClipboard(torrentId);

  return (
    <IconButton
      href={playlistUrl ?? "#"}
      onClick={copyPlaylistUrlToClipboard}
      disabled={disabled || !playlistUrl}
      title={t("action.copyPlaylistUrl")}
    >
      <FaClipboardList className="hover:text-green-500" />
    </IconButton>
  );
};

export const PlaylistTextButton: React.FC<PlaylistButtonProps> = ({
  torrentId,
  disabled,
}) => {
  const { playlistUrl, copyPlaylistUrlToClipboard } =
    usePlaylistClipboard(torrentId);

  return (
    <Button
      onClick={copyPlaylistUrlToClipboard}
      disabled={disabled || !playlistUrl}
      variant="secondary"
      size="sm"
      className="shrink-0"
    >
      <FaClipboardList className="w-3 h-3" />
      {t("action.playlist")}
    </Button>
  );
};

export const PlaylistLink: React.FC<Pick<PlaylistButtonProps, "torrentId">> = ({
  torrentId,
}) => {
  const { playlistUrl, copyPlaylistUrlToClipboard } =
    usePlaylistClipboard(torrentId);

  if (!playlistUrl) {
    return (
      <span className="text-tertiary">{t("action.playlistUnavailable")}</span>
    );
  }

  return (
    <a
      href={playlistUrl}
      onClick={(e) => {
        e.preventDefault();
        copyPlaylistUrlToClipboard();
      }}
      className="text-blue-500 hover:underline cursor-pointer"
    >
      {t("action.copyPlaylistUrl")}
    </a>
  );
};
