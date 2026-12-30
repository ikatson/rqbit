import React, { useContext, useEffect, useState } from "react";
import { Trans } from "react-i18next";
import { t } from "../../i18n";
import { TabbedConfigModal } from "../modal/TabbedConfigModal";
import { RateLimitsTab } from "./RateLimitsTab";
import { APIContext } from "../../context";
import { LimitsConfig, ErrorDetails } from "../../api-types";
import { ErrorWithLabel } from "../../rqbit-web";
import { Spinner } from "../Spinner";
import { Modal } from "../modal/Modal";
import { ModalBody } from "../modal/ModalBody";

export interface ConfigModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const ConfigModal: React.FC<ConfigModalProps> = ({
  isOpen,
  onClose,
}) => {
  const [limits, setLimits] = useState<LimitsConfig>({
    upload_bps: null,
    download_bps: null,
  });
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<ErrorWithLabel | null>(null);

  const API = useContext(APIContext);

  useEffect(() => {
    if (isOpen) {
      setLoading(true);
      setError(null);
      API.getLimits()
        .then((config) => {
          setLimits(config);
        })
        .catch((e: ErrorDetails) => {
          setError({ text: t("config.loadLimitsError"), details: e });
        })
        .finally(() => setLoading(false));
    }
  }, [isOpen, API]);

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await API.setLimits(limits);
      onClose();
    } catch (e) {
      setError({
        text: t("config.saveLimitsError"),
        details: e as ErrorDetails,
      });
    } finally {
      setSaving(false);
    }
  };

  if (loading && isOpen) {
    return (
      <Modal isOpen={isOpen} onClose={onClose} title={t("config.title")}>
        <ModalBody>
          <div className="flex justify-center p-4">
            <Spinner />
          </div>
        </ModalBody>
      </Modal>
    );
  }

  return (
    <TabbedConfigModal
      isOpen={isOpen}
      onClose={onClose}
      title={t("config.title")}
      tabs={[
        {
          id: "limits",
          label: t("config.rateLimitsTab"),
          content: (
            <RateLimitsTab
              downloadBps={limits.download_bps}
              uploadBps={limits.upload_bps}
              onDownloadBpsChange={(v) =>
                setLimits((l) => ({ ...l, download_bps: v }))
              }
              onUploadBpsChange={(v) =>
                setLimits((l) => ({ ...l, upload_bps: v }))
              }
            />
          ),
        },
        {
          id: "other",
          label: t("config.otherTab"),
          content: (
            <div className="text-secondary py-2">
              <p>
                <Trans
                  i18nKey="config.otherParameters"
                  components={{
                    code: (
                      <code className="bg-surface-sunken px-1 rounded text-sm" />
                    ),
                  }}
                  values={{ command: "rqbit" }}
                />
              </p>
              <p className="mt-2">
                <Trans
                  i18nKey="config.help"
                  components={{
                    code: (
                      <code className="bg-surface-sunken px-1 rounded text-sm" />
                    ),
                  }}
                  values={{ command: "rqbit --help" }}
                />
              </p>
            </div>
          ),
        },
      ]}
      onSave={handleSave}
      isSaving={saving}
      error={error}
      showResetButton={false}
    />
  );
};
