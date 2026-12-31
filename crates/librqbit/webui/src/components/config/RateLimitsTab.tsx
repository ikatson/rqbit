import React from "react";
import { Fieldset } from "../forms/Fieldset";
import { FormInput } from "../forms/FormInput";
import { formatBytes } from "../../helper/formatBytes";
import { t } from "../../i18n";

export interface RateLimitsTabProps {
  downloadBps: number | null | undefined;
  uploadBps: number | null | undefined;
  onDownloadBpsChange: (value: number | null) => void;
  onUploadBpsChange: (value: number | null) => void;
}

export const RateLimitsTab: React.FC<RateLimitsTabProps> = ({
  downloadBps,
  uploadBps,
  onDownloadBpsChange,
  onUploadBpsChange,
}) => {
  return (
    <Fieldset>
      <FormInput
        label={t("config.downloadLimit")}
        name="download_bps"
        inputType="number"
        value={downloadBps?.toString() ?? ""}
        onChange={(e) => {
          const val = e.target.valueAsNumber;
          onDownloadBpsChange(isNaN(val) || val <= 0 ? null : val);
        }}
        help={
          downloadBps && downloadBps > 0
            ? t("config.downloadLimitActive", {
                rate: formatBytes(downloadBps),
              })
            : t("config.downloadLimitDisabled")
        }
      />
      <FormInput
        label={t("config.uploadLimit")}
        name="upload_bps"
        inputType="number"
        value={uploadBps?.toString() ?? ""}
        onChange={(e) => {
          const val = e.target.valueAsNumber;
          onUploadBpsChange(isNaN(val) || val <= 0 ? null : val);
        }}
        help={
          uploadBps && uploadBps > 0
            ? t("config.uploadLimitActive", { rate: formatBytes(uploadBps) })
            : t("config.uploadLimitDisabled")
        }
      />
    </Fieldset>
  );
};
