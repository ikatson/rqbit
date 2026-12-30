import React, { useState } from "react";
import { RqbitDesktopConfig } from "./configuration";
import { invokeAPI } from "./api";
import { ErrorDetails } from "rqbit-webui/src/api-types";
import { t } from "rqbit-webui/src/i18n";
import { ErrorWithLabel } from "rqbit-webui/src/rqbit-web";
import { FormCheckbox } from "rqbit-webui/src/components/forms/FormCheckbox";
import { FormInput as FI } from "rqbit-webui/src/components/forms/FormInput";
import { Fieldset } from "rqbit-webui/src/components/forms/Fieldset";
import {
  TabbedConfigModal,
  ConfigTab,
} from "rqbit-webui/src/components/modal/TabbedConfigModal";
import { RateLimitsTab } from "rqbit-webui/src/components/config/RateLimitsTab";

const FormCheck: React.FC<{
  label: string;
  name: string;
  checked: boolean;
  onChange: React.ChangeEventHandler<HTMLInputElement>;
  disabled?: boolean;
  help?: string;
}> = ({ label, name, checked, onChange, disabled, help }) => {
  return (
    <FormCheckbox
      label={label}
      name={name}
      checked={checked}
      onChange={onChange}
      disabled={disabled}
      help={help}
    />
  );
};

const FormInput: React.FC<{
  label: string;
  name: string;
  value: string | number;
  inputType: string;
  onChange: React.ChangeEventHandler<HTMLInputElement>;
  disabled?: boolean;
  help?: string;
}> = ({ label, name, value, inputType, onChange, disabled, help }) => {
  return (
    <FI
      inputType={inputType}
      name={name}
      value={value as string}
      onChange={onChange}
      disabled={disabled}
      label={label}
      help={help}
    />
  );
};

export const ConfigModal: React.FC<{
  show: boolean;
  handleStartReconfigure: () => void;
  handleConfigured: (config: RqbitDesktopConfig) => void;
  handleCancel?: () => void;
  initialConfig: RqbitDesktopConfig;
  defaultConfig: RqbitDesktopConfig;
}> = ({
  show,
  handleStartReconfigure,
  handleConfigured,
  handleCancel,
  initialConfig,
  defaultConfig,
}) => {
  const [config, setConfig] = useState<RqbitDesktopConfig>(initialConfig);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<ErrorWithLabel | null>(null);

  const handleInputChange: React.ChangeEventHandler<HTMLInputElement> = (e) => {
    const name: string = e.target.name;
    let value: string | number = e.target.value;
    if (e.target.type == "number") {
      value = e.target.valueAsNumber;
    }
    const [mainField, subField] = name.split(".", 2);

    if (subField) {
      setConfig((prevConfig: any) => ({
        ...prevConfig,
        [mainField]: {
          ...prevConfig[mainField],
          [subField]: value,
        },
      }));
    } else {
      setConfig((prevConfig) => ({
        ...prevConfig,
        [name]: value,
      }));
    }
  };

  const handleToggleChange: React.ChangeEventHandler<HTMLInputElement> = (
    e,
  ) => {
    const name: string = e.target.name;
    const [mainField, subField] = name.split(".", 2);

    if (subField) {
      setConfig((prevConfig: any) => ({
        ...prevConfig,
        [mainField]: {
          ...prevConfig[mainField],
          [subField]: !prevConfig[mainField][subField],
        },
      }));
    } else {
      setConfig((prevConfig: any) => ({
        ...prevConfig,
        [name]: !prevConfig[name],
      }));
    }
  };

  const handleOkClick = () => {
    setError(null);
    handleStartReconfigure();
    setLoading(true);
    invokeAPI<{}>("config_change", { config }).then(
      () => {
        setLoading(false);
        handleConfigured(config);
      },
      (e: ErrorDetails) => {
        setLoading(false);
        setError({
          text: t("desktop.saveError"),
          details: e,
        });
      },
    );
  };

  const tabs: ConfigTab[] = [
    {
      id: "home",
      label: t("desktop.homeTab"),
      content: (
        <Fieldset>
          <FormInput
            label={t("desktop.downloadFolder")}
            name="default_download_location"
            value={config.default_download_location}
            inputType="text"
            onChange={handleInputChange}
            help={t("desktop.downloadFolderHelp")}
          />
          {defaultConfig.disable_upload !== undefined &&
            config.disable_upload !== undefined && (
              <FormCheck
                label={t("desktop.disableUpload")}
                name="disable_upload"
                checked={config.disable_upload}
                onChange={handleToggleChange}
                help={t("desktop.disableUploadHelp")}
              />
            )}
        </Fieldset>
      ),
    },
    {
      id: "dht",
      label: t("desktop.dhtTab"),
      content: (
        <Fieldset>
          <FormCheck
            label={t("desktop.enableDht")}
            name="dht.disable"
            checked={!config.dht.disable}
            onChange={handleToggleChange}
            help={t("desktop.enableDhtHelp")}
          />
          <FormCheck
            label={t("desktop.dhtPersistence")}
            name="dht.disable_persistence"
            checked={!config.dht.disable_persistence}
            onChange={handleToggleChange}
            disabled={config.dht.disable}
            help={t("desktop.dhtPersistenceHelp")}
          />
          <FormInput
            label={t("desktop.dhtFilename")}
            name="dht.persistence_filename"
            value={config.dht.persistence_filename}
            inputType="text"
            disabled={config.dht.disable}
            onChange={handleInputChange}
            help={t("desktop.dhtFilenameHelp")}
          />
        </Fieldset>
      ),
    },
    {
      id: "session",
      label: t("desktop.sessionTab"),
      content: (
        <Fieldset>
          <FormCheck
            label={t("desktop.sessionPersistence")}
            name="persistence.disable"
            checked={!config.persistence.disable}
            onChange={handleToggleChange}
            help={t("desktop.sessionPersistenceHelp")}
          />
          <FormInput
            label={t("desktop.persistenceFolder")}
            name="persistence.folder"
            inputType="text"
            value={config.persistence.folder}
            onChange={handleInputChange}
            disabled={config.persistence.disable}
          />
          <FormCheck
            label={t("desktop.fastResume")}
            name="persistence.fastresume"
            checked={config.persistence.fastresume}
            onChange={handleToggleChange}
            help={t("desktop.fastResumeHelp")}
          />
          <RateLimitsTab
            downloadBps={config.ratelimits.download_bps}
            uploadBps={config.ratelimits.upload_bps}
            onDownloadBpsChange={(v) =>
              setConfig((c) => ({
                ...c,
                ratelimits: { ...c.ratelimits, download_bps: v },
              }))
            }
            onUploadBpsChange={(v) =>
              setConfig((c) => ({
                ...c,
                ratelimits: { ...c.ratelimits, upload_bps: v },
              }))
            }
          />
        </Fieldset>
      ),
    },
    {
      id: "connection",
      label: t("desktop.connectionTab"),
      content: (
        <Fieldset>
          <FormCheck
            label={t("desktop.listenTcp")}
            name="connections.enable_tcp_listen"
            checked={config.connections.enable_tcp_listen}
            onChange={handleToggleChange}
            help={t("desktop.listenTcpHelp")}
          />
          <FormCheck
            label={t("desktop.listenUtp")}
            name="connections.enable_utp"
            checked={config.connections.enable_utp}
            onChange={handleToggleChange}
            help={t("desktop.listenUtpHelp")}
          />
          <FormCheck
            label={t("desktop.upnpForward")}
            name="connections.enable_upnp_port_forward"
            checked={config.connections.enable_upnp_port_forward}
            onChange={handleToggleChange}
            help={t("desktop.upnpForwardHelp")}
          />
          <FormCheck
            label={t("desktop.disableOutgoingTcp")}
            name="connections.enable_tcp_outgoing"
            checked={!config.connections.enable_tcp_outgoing}
            onChange={handleToggleChange}
            help={t("desktop.disableOutgoingTcpHelp")}
          />
          <FormInput
            inputType="text"
            label={t("desktop.socksProxy")}
            name="connections.socks_proxy"
            value={config.connections.socks_proxy}
            onChange={handleInputChange}
            help={t("desktop.socksProxyHelp")}
          />
          <FormInput
            inputType="number"
            label={t("desktop.port")}
            name="connections.listen_port"
            value={config.connections.listen_port}
            disabled={
              !config.connections.enable_tcp_listen &&
              !config.connections.enable_utp
            }
            onChange={handleInputChange}
            help={t("desktop.portHelp")}
          />
          <FormInput
            label={t("desktop.connectTimeout")}
            inputType="number"
            name="connections.peer_connect_timeout"
            value={config.connections.peer_connect_timeout}
            onChange={handleInputChange}
            help={t("desktop.connectTimeoutHelp")}
          />
          <FormInput
            label={t("desktop.readWriteTimeout")}
            inputType="number"
            name="connections.peer_read_write_timeout"
            value={config.connections.peer_read_write_timeout}
            onChange={handleInputChange}
            help={t("desktop.readWriteTimeoutHelp")}
          />
        </Fieldset>
      ),
    },
    {
      id: "http_api",
      label: t("desktop.apiTab"),
      content: (
        <Fieldset>
          <FormCheck
            label={t("desktop.enableApi")}
            name="http_api.disable"
            checked={!config.http_api.disable}
            onChange={handleToggleChange}
            help={t("desktop.enableApiHelp")}
          />
          <FormCheck
            label={t("desktop.readOnly")}
            name="http_api.read_only"
            checked={config.http_api.read_only}
            disabled={config.http_api.disable}
            onChange={handleToggleChange}
            help={t("desktop.readOnlyHelp")}
          />
          <FormInput
            label={t("desktop.listenAddress")}
            inputType="text"
            name="http_api.listen_addr"
            value={config.http_api.listen_addr}
            disabled={config.http_api.disable}
            onChange={handleInputChange}
            help={t("desktop.listenAddressHelp", {
              url: `http://${config.http_api.listen_addr}`,
            })}
          />
        </Fieldset>
      ),
    },
    {
      id: "upnp",
      label: t("desktop.upnpTab"),
      content: (
        <Fieldset>
          <FormCheck
            label={t("desktop.enableUpnp")}
            name="upnp.enable_server"
            checked={config.upnp.enable_server}
            onChange={handleToggleChange}
            help={t("desktop.enableUpnpHelp")}
          />
          <FormInput
            inputType="text"
            label={t("desktop.friendlyName")}
            name="upnp.server_friendly_name"
            value={config.upnp.server_friendly_name}
            disabled={!config.upnp.enable_server}
            onChange={handleInputChange}
            help={t("desktop.friendlyNameHelp")}
          />
        </Fieldset>
      ),
    },
  ];

  return (
    <TabbedConfigModal
      isOpen={show}
      onClose={handleCancel}
      title={t("desktop.configure")}
      tabs={tabs}
      onSave={handleOkClick}
      onReset={() => setConfig(defaultConfig)}
      showResetButton={true}
      isSaving={loading}
      error={error}
    />
  );
};
