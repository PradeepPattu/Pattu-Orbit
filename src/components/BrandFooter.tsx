import React from "react";

interface BrandFooterProps {
  leftText?: string;
  compact?: boolean;
}

export const BrandFooter: React.FC<BrandFooterProps> = ({
  leftText = "Pattu orbit: Everything floating, everything yours.",
  compact = false,
}) => {
  return (
    <div
      className="orbit-footer"
      style={compact ? { padding: "3px 8px", minHeight: 22 } : undefined}
    >
      <span
        style={{
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        }}
      >
        {leftText}
      </span>
      <span className="orbit-credit" data-testid="brand-credit">
        Created by Pattu
      </span>
    </div>
  );
};
