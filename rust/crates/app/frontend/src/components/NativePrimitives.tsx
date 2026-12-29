import React, { useId } from 'react';
import { ChevronDown, ChevronRight } from 'lucide-react';
import {
  entradaDecimalValida,
  entradaInteiraValida,
  entradaTextoValida,
} from '../data/pythonSourceData';

interface ExplanationDropdownProps {
  chave: string;
  titulo: string;
  open: boolean;
  onToggle: (chave: string) => void;
  children: React.ReactNode;
  accent?: 'normal' | 'warning';
  className?: string;
}

export function ExplanationDropdown({
  chave,
  titulo,
  open,
  onToggle,
  children,
  accent = 'normal',
  className = '',
}: ExplanationDropdownProps) {
  const contentId = useId();
  const titleColor =
    accent === 'warning' ? 'var(--mf-warning-text)' : 'var(--mf-text-secondary)';

  return (
    <div className={className}>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={contentId}
        onClick={() => onToggle(chave)}
        className="mf-focus group inline-flex w-full items-center gap-1.5 rounded-[5px] px-1 py-1 text-left text-[12px] font-semibold transition-colors duration-150 hover:bg-[var(--mf-surface-hover)]"
        style={{ color: titleColor }}
      >
        {open ? (
          <ChevronDown
            className="h-3.5 w-3.5 shrink-0"
            style={{ color: accent === 'warning' ? 'var(--mf-warning-text)' : 'var(--mf-accent)' }}
            aria-hidden="true"
          />
        ) : (
          <ChevronRight
            className="h-3.5 w-3.5 shrink-0"
            style={{ color: accent === 'warning' ? 'var(--mf-warning-text)' : 'var(--mf-text-muted)' }}
            aria-hidden="true"
          />
        )}
        <span className="min-w-0 break-words leading-snug">{titulo}</span>
      </button>

      {open && (
        <div
          id={contentId}
          className="mf-settle mt-0.5 ml-5 pb-1 text-[12px] leading-relaxed"
          style={{
            color: accent === 'warning' ? 'var(--mf-warning-text)' : 'var(--mf-text-muted)',
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}

interface StrictInputProps {
  id?: string;
  value: string;
  onChange: (value: string) => void;
  onCommit?: () => void;
  tipo: 'inteiro' | 'decimal' | 'texto';
  maximo?: number;
  placeholder?: string;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
  widthClass?: string;
}

function isValidProposal(tipo: 'inteiro' | 'decimal' | 'texto', proposto: string, maximo?: number): boolean {
  if (tipo === 'inteiro') return entradaInteiraValida(proposto, maximo);
  if (tipo === 'decimal') return entradaDecimalValida(proposto);
  return entradaTextoValida(proposto);
}

export function StrictInput({
  id,
  value,
  onChange,
  onCommit,
  tipo,
  maximo,
  placeholder,
  disabled = false,
  ariaLabel,
  className = '',
  widthClass = 'w-full',
}: StrictInputProps) {
  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const proposta = e.target.value;
    if (isValidProposal(tipo, proposta, maximo)) {
      onChange(proposta);
    }
  };

  const handlePaste = (e: React.ClipboardEvent<HTMLInputElement>) => {
    const colado = e.clipboardData.getData('text');
    const target = e.currentTarget;
    const inicio = target.selectionStart ?? value.length;
    const fim = target.selectionEnd ?? value.length;
    const proposta = value.slice(0, inicio) + colado + value.slice(fim);
    if (!isValidProposal(tipo, proposta, maximo)) {
      e.preventDefault();
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' && onCommit) {
      onCommit();
    }
  };

  return (
    <input
      id={id}
      type="text"
      inputMode={tipo === 'inteiro' ? 'numeric' : tipo === 'decimal' ? 'decimal' : 'text'}
      value={value}
      disabled={disabled}
      aria-label={ariaLabel}
      placeholder={placeholder}
      onChange={handleChange}
      onPaste={handlePaste}
      onBlur={onCommit}
      onKeyDown={handleKeyDown}
      className={`mf-focus h-[30px] rounded-[5px] px-2.5 text-[12px] tabular-nums transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-55 ${widthClass} ${className}`}
      style={{
        backgroundColor: 'var(--mf-surface)',
        color: 'var(--mf-text)',
        border: '1px solid var(--mf-border-strong)',
      }}
    />
  );
}

interface NativeButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'destructive' | 'ghost';
  size?: 'default' | 'sm' | 'hero';
}

export const NativeButton = React.forwardRef<HTMLButtonElement, NativeButtonProps>(
  function NativeButton(
    { variant = 'secondary', size = 'default', className = '', style, children, ...props },
    ref
  ) {
    const sizeClass =
      size === 'hero'
        ? 'h-[40px] px-4 text-[13px] font-bold tracking-wide'
        : size === 'sm'
        ? 'h-[28px] px-2.5 text-[12px] font-medium'
        : 'h-[32px] px-3 text-[12px] font-medium';

    let variantStyle: React.CSSProperties = {};
    let hoverClass = '';

    if (variant === 'primary') {
      variantStyle = {
        backgroundColor: 'var(--mf-accent)',
        color: 'var(--mf-accent-text)',
        border: '1px solid transparent',
      };
      hoverClass = 'hover:bg-[var(--mf-accent-hover)] active:bg-[var(--mf-accent-pressed)]';
    } else if (variant === 'destructive') {
      variantStyle = {
        backgroundColor: 'var(--mf-danger)',
        color: '#ffffff',
        border: '1px solid transparent',
      };
      hoverClass = 'hover:bg-[var(--mf-danger-hover)] active:bg-[var(--mf-danger-pressed)]';
    } else if (variant === 'ghost') {
      variantStyle = {
        backgroundColor: 'transparent',
        color: 'var(--mf-text-secondary)',
        border: '1px solid transparent',
      };
      hoverClass = 'hover:bg-[var(--mf-surface-hover)] hover:text-[var(--mf-text)]';
    } else {
      variantStyle = {
        backgroundColor: 'var(--mf-surface-alt)',
        color: 'var(--mf-text)',
        border: '1px solid var(--mf-border-strong)',
      };
      hoverClass = 'hover:bg-[var(--mf-surface-hover)]';
    }

    return (
      <button
        ref={ref}
        type="button"
        className={`mf-focus inline-flex shrink-0 items-center justify-center gap-1.5 rounded-[5px] whitespace-nowrap transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-55 ${sizeClass} ${hoverClass} ${className}`}
        style={{ ...variantStyle, ...style }}
        {...props}
      >
        {children}
      </button>
    );
  }
);
