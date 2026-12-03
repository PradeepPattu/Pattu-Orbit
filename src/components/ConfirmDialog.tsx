import React from "react";
import { AlertTriangle } from "lucide-react";
import { BrandFooter } from "./BrandFooter";

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export const ConfirmDialog: React.FC<ConfirmDialogProps> = ({
  open,
  title,
  message,
  confirmLabel = "Confirm",
  cancelLabel = "Cancel",
  danger = false,
  onConfirm,
  onCancel,
}) => {
  if (!open) return null;

  return (
    <div className="orbit-modal-backdrop" role="dialog" aria-modal="true">
      <div className="orbit-modal" style={{ maxWidth: 420 }}>
        <div className="orbit-header">
          <div className="orbit-row">
            <AlertTriangle
              size={16}
              color={danger ? "var(--danger)" : "var(--warning)"}
            />
            <strong>{title}</strong>
          </div>
        </div>
        <div style={{ padding: 16, lineHeight: 1.5 }}>{message}</div>
        <div
          className="orbit-row"
          style={{ justifyContent: "flex-end", padding: "0 16px 14px" }}
        >
          <button type="button" className="orbit-btn" onClick={onCancel}>
            {cancelLabel}
          </button>
          <button
            type="button"
            className={`orbit-btn ${
              danger ? "orbit-btn-danger" : "orbit-btn-primary"
            }`}
            onClick={onConfirm}
          >
            {confirmLabel}
          </button>
        </div>
        <BrandFooter compact leftText="Confirmation required" />
      </div>
    </div>
  );
};
