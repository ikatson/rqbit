import { useContext } from "react";
import { APIContext } from "../../context";
import { t } from "../../i18n";
import { ErrorComponent } from "../ErrorComponent";
import { LogStream } from "../LogStream";
import { Modal } from "./Modal";
import { ModalFooter } from "./ModalFooter";
import { ModalBody } from "./ModalBody";
import { Button } from "../buttons/Button";

interface Props {
  show: boolean;
  onClose: () => void;
}

export const LogStreamModal: React.FC<Props> = ({ show, onClose }) => {
  const api = useContext(APIContext);
  let logsUrl = api.getStreamLogsUrl();

  return (
    <Modal
      isOpen={show}
      onClose={onClose}
      title={t("dialog.serverLogs")}
      className="max-w-7xl"
    >
      <ModalBody>
        {logsUrl ? (
          <LogStream url={logsUrl} />
        ) : (
          <ErrorComponent
            error={{ text: t("dialog.logsUnavailable") }}
          ></ErrorComponent>
        )}
      </ModalBody>
      <ModalFooter>
        <Button variant="primary" onClick={onClose}>
          {t("action.close")}
        </Button>
      </ModalFooter>
    </Modal>
  );
};
