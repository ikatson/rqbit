import { useState } from "react";
import { CgLink } from "react-icons/cg";
import { t } from "../../i18n";
import { UploadButton } from "./UploadButton";
import { Modal } from "../modal/Modal";
import { Button } from "./Button";
import { ModalBody } from "../modal/ModalBody";
import { ModalFooter } from "../modal/ModalFooter";
import { FormInput } from "../forms/FormInput";

export const MagnetInput = ({ className }: { className?: string }) => {
  const [magnet, setMagnet] = useState<string | null>(null);
  const [inputValue, setInputValue] = useState("");
  const [modalIsOpen, setModalIsOpen] = useState(false);

  const submit = () => {
    setMagnet(inputValue);
    setInputValue("");
    setModalIsOpen(false);
  };

  const clear = () => {
    setModalIsOpen(false);
    setMagnet(null);
  };

  return (
    <>
      <UploadButton
        onClick={() => {
          setModalIsOpen(true);
        }}
        data={magnet}
        className={`group ${className}`}
        resetData={() => setMagnet(null)}
      >
        <CgLink className="text-blue-500 group-hover:text-white dark:text-white" />
        <div>{t("action.addFromMagnet")}</div>
      </UploadButton>

      <Modal isOpen={modalIsOpen} onClose={clear} title={t("dialog.addMagnet")}>
        <ModalBody>
          <FormInput
            autoFocus
            value={inputValue}
            name="magnet"
            onChange={(e) => setInputValue(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !!inputValue) {
                submit();
              }
            }}
            placeholder="magnet:?xt=urn:btih:..."
            help={t("dialog.magnetHelp")}
          />
        </ModalBody>

        <ModalFooter>
          <Button variant="cancel" onClick={clear}>
            {t("action.cancel")}
          </Button>
          <Button disabled={!inputValue} variant="primary" onClick={submit}>
            {t("action.add")}
          </Button>
        </ModalFooter>
      </Modal>
    </>
  );
};
