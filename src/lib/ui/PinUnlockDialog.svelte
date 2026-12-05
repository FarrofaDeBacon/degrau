<script lang="ts">
  import { onDestroy } from "svelte";
  import { goto } from "$app/navigation";
  import { _ } from "$lib/i18n";
  import { extractPanelLockedSeconds, getPanelRepository } from "$lib/data";
  import { formatCountdownMmSs } from "$lib/panel/format";
  import { panelSession } from "$lib/panel/session.svelte";
  import Button from "./Button.svelte";
  import Dialog from "./Dialog.svelte";
  import NumericKeypad from "./NumericKeypad.svelte";

  interface Props {
    open?: boolean;
    title: string;
    description: string;
    onUnlocked: (token: string) => void | Promise<void>;
    onCancel?: () => void;
  }

  let {
    open = $bindable(false),
    title,
    description,
    onUnlocked,
    onCancel,
  }: Props = $props();

  let pin = $state("");
  let errorMsg = $state<string | null>(null);
  let submitting = $state(false);
  let lockedRemaining = $state(0);
  let countdownInterval: ReturnType<typeof setInterval> | null = null;

  function stopCountdown() {
    if (countdownInterval) {
      clearInterval(countdownInterval);
      countdownInterval = null;
    }
    lockedRemaining = 0;
  }

  function startCountdown(seconds: number) {
    lockedRemaining = Math.max(0, Math.ceil(seconds));
    if (countdownInterval) {
      clearInterval(countdownInterval);
      countdownInterval = null;
    }
    if (lockedRemaining <= 0) return;

    countdownInterval = setInterval(() => {
      if (lockedRemaining > 1) {
        lockedRemaining -= 1;
      } else {
        stopCountdown();
        void refreshStatus();
      }
    }, 1000);
  }

  async function refreshStatus() {
    try {
      const status = await getPanelRepository().getPanelStatus();
      if (status.locked_until_seconds_remaining > 0) {
        startCountdown(status.locked_until_seconds_remaining);
      } else {
        stopCountdown();
      }
    } catch {
      // Manter estado atual
    }
  }

  $effect(() => {
    if (open) {
      pin = "";
      errorMsg = null;
      submitting = false;
      void refreshStatus();
    } else {
      stopCountdown();
    }
  });

  function handleDigit(digit: string) {
    if (!open || lockedRemaining > 0 || submitting) return;
    if (pin.length < 6) {
      pin = `${pin}${digit}`;
      errorMsg = null;
    }
  }

  function handleBackspace() {
    if (!open || lockedRemaining > 0 || submitting) return;
    pin = pin.slice(0, -1);
  }

  function handleClear() {
    if (!open || lockedRemaining > 0 || submitting) return;
    pin = "";
  }

  async function handleConfirm() {
    if (!open || lockedRemaining > 0 || submitting) return;
    errorMsg = null;
    if (!/^\d{4,6}$/.test(pin)) {
      errorMsg = $_("panel.gate.pinLengthError");
      return;
    }
    submitting = true;
    try {
      const res = await getPanelRepository().unlockParentPanel(pin);
      pin = "";
      stopCountdown();
      panelSession.unlock(res.token, res.idle_timeout_seconds);
      open = false;
      await onUnlocked(res.token);
    } catch (err) {
      pin = "";
      const lockedSecs = extractPanelLockedSeconds(err);
      if (lockedSecs !== null) {
        startCountdown(lockedSecs);
        errorMsg = null;
      } else {
        errorMsg = $_("panel.gate.wrongPin");
      }
    } finally {
      submitting = false;
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!open || lockedRemaining > 0 || submitting) return;
    if (/^\d$/.test(event.key)) {
      event.preventDefault();
      handleDigit(event.key);
    } else if (event.key === "Backspace") {
      event.preventDefault();
      handleBackspace();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void handleConfirm();
    }
  }

  function handleClose() {
    open = false;
    onCancel?.();
  }

  onDestroy(() => {
    stopCountdown();
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<Dialog bind:open {title} {description} onClose={handleClose}>
  <div class="space-y-4" data-testid="pin-unlock-dialog">
    <div
      aria-label={$_("panel.gate.pinInputAria")}
      data-testid="pin-dialog-display"
      class="flex h-12 items-center justify-center gap-3 rounded-lg border border-input bg-surface-subtle/60 px-4 text-2xl font-bold tracking-widest text-text"
    >
      {#if pin.length === 0}
        <span class="text-sm font-normal tracking-normal text-text-muted">
          ••••
        </span>
      {:else}
        {#each Array.from({ length: pin.length }, (_v, i) => i) as idx (idx)}
          <span aria-hidden="true">●</span>
        {/each}
      {/if}
    </div>

    {#if lockedRemaining > 0}
      <p
        role="alert"
        class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-center text-sm font-medium text-gentle-foreground tabular-nums"
        data-testid="pin-dialog-locked-countdown"
      >
        {$_("panel.gate.lockedMessage", {
          values: { time: formatCountdownMmSs(lockedRemaining) },
        })}
      </p>
    {:else if errorMsg}
      <p
        role="alert"
        class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-center text-sm text-gentle-foreground"
        data-testid="pin-dialog-error"
      >
        {errorMsg}
      </p>
    {/if}

    <NumericKeypad
      disabled={lockedRemaining > 0 || submitting}
      onDigit={handleDigit}
      onBackspace={handleBackspace}
      onClear={handleClear}
      onConfirm={() => {
        void handleConfirm();
      }}
    />

    <div class="text-center">
      <Button
        variant="ghost"
        size="sm"
        onclick={() => {
          open = false;
          void goto("/panel");
        }}
      >
        {$_("panel.gate.forgotPinButton")}
      </Button>
    </div>
  </div>

  {#snippet footer()}
    <Button variant="secondary" onclick={handleClose}>
      {$_("panel.pinDialog.cancelButton")}
    </Button>
  {/snippet}
</Dialog>
