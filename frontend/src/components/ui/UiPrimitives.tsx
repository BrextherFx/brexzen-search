import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode, Ref } from 'react';
import { Search, X } from 'lucide-react';

export type UiButtonVariant = 'default' | 'primary' | 'danger' | 'ghost';
export type UiButtonSize = 'sm' | 'md';

export interface UiButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: UiButtonVariant;
  size?: UiButtonSize;
  active?: boolean;
  icon?: ReactNode;
}

export function UiButton({
  variant = 'default',
  size = 'sm',
  active = false,
  icon,
  children,
  className = '',
  type = 'button',
  ...rest
}: UiButtonProps) {
  const variantCls =
    variant === 'primary'
      ? 'btn-primary'
      : variant === 'danger'
        ? 'btn-danger'
        : variant === 'ghost'
          ? 'ui-btn-ghost'
          : '';
  const sizeCls = size === 'sm' ? 'btn-sm' : '';
  const activeCls = active ? 'is-active' : '';
  return (
    <button
      type={type}
      className={`btn ui-btn ${variantCls} ${sizeCls} ${activeCls} ${className}`.trim()}
      {...rest}
    >
      {icon}
      {children}
    </button>
  );
}

export function UiBadge({
  children,
  tone = 'neutral',
  className = '',
}: {
  children: ReactNode;
  tone?: 'neutral' | 'accent' | 'success' | 'warn';
  className?: string;
}) {
  return <span className={`ui-badge tone-${tone} ${className}`.trim()}>{children}</span>;
}

export function UiKeycap({ children }: { children: ReactNode }) {
  return <kbd className="ui-keycap">{children}</kbd>;
}

export interface UiFieldInputProps extends InputHTMLAttributes<HTMLInputElement> {
  inputRef?: Ref<HTMLInputElement>;
}

export function UiFieldInput({ className = '', inputRef, ...rest }: UiFieldInputProps) {
  return <input ref={inputRef} className={`field-input ui-field-input ${className}`.trim()} {...rest} />;
}

export function UiSearchInput({
  value,
  onChange,
  placeholder = 'Search…',
  kbd,
  width,
  inputRef,
  onClear,
  onKeyDown,
  className = '',
  inputClassName = '',
}: {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
  kbd?: string;
  width?: number | string;
  inputRef?: Ref<HTMLInputElement>;
  onClear?: () => void;
  onKeyDown?: (e: React.KeyboardEvent<HTMLInputElement>) => void;
  className?: string;
  inputClassName?: string;
}) {
  return (
    <div
      className={`ui-search-wrap ${className}`.trim()}
      style={width !== undefined ? { width } : undefined}
    >
      <Search size={14} strokeWidth={1.6} aria-hidden="true" />
      <input
        ref={inputRef}
        className={`ui-search-field ${inputClassName}`.trim()}
        placeholder={placeholder}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {value && onClear ? (
        <button
          type="button"
          className="ui-search-clear"
          title="Clear search"
          onClick={onClear}
        >
          <X size={12} strokeWidth={1.6} />
        </button>
      ) : kbd ? (
        <UiKeycap>{kbd}</UiKeycap>
      ) : null}
    </div>
  );
}

export function UiPageHeader({
  title,
  subtitle,
  count,
  actions,
}: {
  title: string;
  subtitle?: string;
  count?: number | string;
  actions?: ReactNode;
}) {
  return (
    <header className="ui-page-header">
      <div className="ui-page-header-meta">
        <div className="ui-page-title-row">
          <h2 className="ui-page-title">{title}</h2>
          {count !== undefined && <UiBadge>{count}</UiBadge>}
        </div>
        {subtitle && <p className="ui-page-subtitle">{subtitle}</p>}
      </div>
      {actions && <div className="ui-page-actions">{actions}</div>}
    </header>
  );
}

export function UiSectionCard({
  title,
  subtitle,
  actions,
  children,
  padded = true,
  className = '',
}: {
  title?: string;
  subtitle?: string;
  actions?: ReactNode;
  children: ReactNode;
  padded?: boolean;
  className?: string;
}) {
  return (
    <section className={`card-section ui-section-card ${padded ? 'card-section-padded' : ''} ${className}`.trim()}>
      {(title || actions) && (
        <div className="ui-section-head">
          <div>
            {title && <div className="ui-section-title">{title}</div>}
            {subtitle && <div className="ui-section-subtitle">{subtitle}</div>}
          </div>
          {actions && <div className="ui-section-actions">{actions}</div>}
        </div>
      )}
      {children}
    </section>
  );
}

export function UiStatTile({
  label,
  value,
  mono = false,
}: {
  label: string;
  value: string | number;
  mono?: boolean;
}) {
  return (
    <div className="ui-stat-tile">
      <span className="ui-stat-label">{label}</span>
      <span className={`ui-stat-value ${mono ? 'is-mono' : ''}`}>{value}</span>
    </div>
  );
}

export function UiSegmented<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
}: {
  options: Array<{ id: T; label: ReactNode }>;
  value: T;
  onChange: (next: T) => void;
  ariaLabel?: string;
}) {
  return (
    <div className="ui-segmented" role="group" aria-label={ariaLabel}>
      {options.map((opt) => (
        <button
          key={opt.id}
          type="button"
          className={`ui-segmented-btn ${value === opt.id ? 'is-active' : ''}`}
          onClick={() => onChange(opt.id)}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}

export function UiToolbar({
  children,
  className = '',
}: {
  children: ReactNode;
  className?: string;
}) {
  return <div className={`ui-toolbar ${className}`.trim()}>{children}</div>;
}

export function UiEmptyState({
  title,
  description,
  icon,
  action,
}: {
  title: string;
  description?: string;
  icon?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="ui-empty-state">
      {icon && <div className="ui-empty-icon">{icon}</div>}
      <div className="ui-empty-title">{title}</div>
      {description && <div className="ui-empty-desc">{description}</div>}
      {action && <div className="ui-empty-action">{action}</div>}
    </div>
  );
}
