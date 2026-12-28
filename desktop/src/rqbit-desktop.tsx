import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { RqbitWebUI } from "rqbit-webui/src/rqbit-web";
import { CurrentDesktopState, RqbitDesktopConfig } from "./configuration";
import { ConfigModal } from "./configure";
import { IconButton } from "rqbit-webui/src/components/buttons/IconButton";
import { BsSliders2 } from "react-icons/bs";
import { APIContext } from "rqbit-webui/src/context";
import { useUIStore } from "rqbit-webui/src/stores/uiStore";
import { invokeAPI, makeAPI } from "./api";

export const RqbitDesktop: React.FC<{
  version: string;
  defaultConfig: RqbitDesktopConfig;
  currentState: CurrentDesktopState;
}> = ({ version, defaultConfig, currentState }) => {
  let [configured, setConfigured] = useState<boolean>(currentState.configured);
  let [config, setConfig] = useState<RqbitDesktopConfig>(
    currentState.config ?? defaultConfig,
  );
  let [configurationOpened, setConfigurationOpened] = useState<boolean>(false);

  const enqueueMagnet = useUIStore((state) => state.enqueueMagnet);

  // Show the "Add Torrent" dialog for magnet links opened through the OS.
  useEffect(() => {
    const takePendingMagnets = async () => {
      const magnets = await invokeAPI<string[]>("take_pending_magnets");
      magnets.forEach(enqueueMagnet);
    };

    const unlisten = listen("magnets-pending", takePendingMagnets);
    // Links that arrived before we started listening, e.g. the one that launched the app.
    unlisten.then(takePendingMagnets).catch(console.error);

    return () => {
      unlisten.then((f) => f()).catch(console.error);
    };
  }, [enqueueMagnet]);

  const configButton = (
    <IconButton
      onClick={() => {
        setConfigurationOpened(true);
      }}
    >
      <BsSliders2 />
    </IconButton>
  );

  return (
    <APIContext.Provider value={makeAPI(config)}>
      {configured && (
        <RqbitWebUI
          title={`Rqbit Desktop`}
          version={version}
          menuButtons={[configButton]}
        ></RqbitWebUI>
      )}
      <ConfigModal
        show={!configured || configurationOpened}
        handleStartReconfigure={() => {
          setConfigured(false);
        }}
        handleCancel={() => {
          setConfigurationOpened(false);
        }}
        handleConfigured={(config) => {
          setConfig(config);
          setConfigurationOpened(false);
          setConfigured(true);
        }}
        initialConfig={config}
        defaultConfig={defaultConfig}
      />
    </APIContext.Provider>
  );
};
