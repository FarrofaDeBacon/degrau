<script lang="ts">
  import { Award, Flame, Play, PlusCircle, Sparkles } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import type { DailyPlan, Track } from "$lib/data";
  import { streakMilestoneMessageKey } from "$lib/messages";
  import Badge from "./Badge.svelte";
  import Button from "./Button.svelte";
  import Card from "./Card.svelte";

  interface Props {
    plan: DailyPlan;
    updatingCount?: boolean;
    onStartTrack: (track: Track) => void;
    onChangeDailyCount: (count: number) => void;
  }

  let {
    plan,
    updatingCount = false,
    onStartTrack,
    onChangeDailyCount,
  }: Props = $props();

  let milestoneKey = $derived(streakMilestoneMessageKey(plan.streak_days));
  let dots = $derived(
    Array.from(
      { length: plan.planned_blocks },
      (_, idx) => idx < plan.completed_blocks,
    ),
  );
  let streakText = $derived.by(() => {
    if (plan.streak_days === 0) {
      return $_("streak.zeroLabel");
    }
    if (plan.streak_days === 1) {
      return $_("streak.singleDay");
    }
    return $_("streak.multipleDays", { values: { days: plan.streak_days } });
  });
</script>

<Card
  title={$_("session.cardTitle")}
  subtitle={$_("session.cardSubtitle")}
  class="space-y-5"
>
  <div class="space-y-5" data-testid="daily-session-card">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div class="space-y-2">
        <div
          class="flex items-center gap-2.5"
          role="img"
          aria-label={$_("session.blocksDotsAriaLabel", {
            values: {
              completed: plan.completed_blocks,
              planned: plan.planned_blocks,
            },
          })}
          data-testid="session-dots"
        >
          {#each dots as filled, idx (idx)}
            <span
              class={`h-4 w-4 rounded-full border-2 transition-colors ${
                filled
                  ? "border-success bg-success"
                  : "border-border bg-surface-subtle"
              }`}
              data-filled={filled ? "true" : "false"}
            ></span>
          {/each}
          <span
            class="tabular-nums ml-1 text-sm font-semibold text-text"
            data-testid="session-progress-text"
          >
            {$_("session.blocksProgressText", {
              values: {
                completed: plan.completed_blocks,
                planned: plan.planned_blocks,
              },
            })}
          </span>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <Badge variant={plan.streak_days > 0 ? "success" : "default"}>
            <Flame class="h-3.5 w-3.5" aria-hidden="true" />
            <span data-testid="session-streak-text">{streakText}</span>
          </Badge>

          {#if plan.session_completed}
            <Badge variant="success">
              <Award class="h-3.5 w-3.5" aria-hidden="true" />
              <span data-testid="session-completed-badge">
                {$_("session.completedBadge")}
              </span>
            </Badge>
          {/if}
        </div>
      </div>

      <div
        class="flex items-center gap-1.5"
        role="group"
        aria-label={$_("session.dailyCountLabel")}
      >
        <span class="mr-1 text-xs font-medium text-text-muted">
          {$_("session.dailyCountLabel")}:
        </span>
        {#each [2, 3] as const as count (count)}
          <Button
            variant={plan.planned_blocks === count ? "primary" : "secondary"}
            size="sm"
            disabled={updatingCount}
            aria-pressed={plan.planned_blocks === count}
            data-testid={`daily-count-${count}`}
            onclick={() => onChangeDailyCount(count)}
          >
            {$_("session.dailyCountOption", { values: { count } })}
          </Button>
        {/each}
      </div>
    </div>

    {#if milestoneKey}
      <div
        class="flex items-center gap-2.5 rounded-lg border border-success/25 bg-success-subtle px-4 py-2.5 text-sm font-medium text-success"
        data-testid="streak-milestone-message"
      >
        <Sparkles class="h-4 w-4 shrink-0" aria-hidden="true" />
        <span>{$_(milestoneKey)}</span>
      </div>
    {/if}

    {#if plan.session_completed}
      <div
        class="rounded-lg border border-success/25 bg-success-subtle/60 p-4 space-y-3"
        data-testid="session-completed-panel"
      >
        <div class="space-y-1">
          <p class="text-base font-bold text-text">
            {$_("session.completedTitle")}
          </p>
          <p class="text-sm text-text-muted">
            {$_("session.completedSubtitle")}
          </p>
        </div>

        {#if plan.next_track}
          {@const extraTrack = plan.next_track}
          <Button
            variant="secondary"
            size="md"
            data-testid="session-one-more-btn"
            onclick={() => onStartTrack(extraTrack)}
          >
            <PlusCircle class="h-4 w-4" aria-hidden="true" />
            <span>{$_("session.oneMoreBlockButton")}</span>
          </Button>
        {/if}
      </div>
    {:else if plan.next_track}
      {@const nextTrack = plan.next_track}
      <div class="flex flex-wrap items-center justify-between gap-4 pt-1">
        <p class="text-sm text-text-muted" data-testid="session-next-track">
          {$_("session.nextTrackLabel", {
            values: { track: $_(`track.${nextTrack}`) },
          })}
        </p>

        <Button
          variant="primary"
          size="lg"
          data-testid="session-start-btn"
          onclick={() => onStartTrack(nextTrack)}
        >
          <Play class="h-4 w-4" aria-hidden="true" />
          <span>
            {plan.completed_blocks === 0
              ? $_("session.startButton")
              : $_("session.continueButton")}
          </span>
        </Button>
      </div>
    {:else}
      <p class="text-sm text-text-muted" data-testid="session-no-eligible-hint">
        {$_("session.noEligibleTrackHint")}
      </p>
    {/if}
  </div>
</Card>
