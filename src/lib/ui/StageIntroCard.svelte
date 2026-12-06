<script lang="ts">
  import { BookOpen, Play } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import type { Track } from "$lib/data";
  import Badge from "./Badge.svelte";
  import Button from "./Button.svelte";
  import Card from "./Card.svelte";
  import FractionText from "./FractionText.svelte";

  interface Props {
    track: Track;
    stageId: string;
    exampleText: string;
    primaryLabel?: string;
    onContinue: () => void;
  }

  let { track, stageId, exampleText, primaryLabel, onContinue }: Props =
    $props();
</script>

<div class="mx-auto max-w-xl space-y-6" data-testid="stage-intro-card">
  <Card class="space-y-6 border-primary/30 p-8">
    <div class="flex flex-wrap items-center gap-2">
      <Badge variant="primary">
        <BookOpen class="h-3.5 w-3.5" aria-hidden="true" />
        <span>{$_("block.introBadge")}</span>
      </Badge>
      <Badge variant="default">{$_(`track.${track}`)}</Badge>
    </div>

    <div class="space-y-2">
      <p class="text-xs font-semibold uppercase tracking-wide text-text-muted">
        {$_("block.introTitle")}
      </p>
      <h1 class="text-2xl font-bold tracking-tight text-text">
        {$_(`stage.${stageId}`)}
      </h1>
    </div>

    <div
      class="rounded-lg border border-primary/25 bg-primary-subtle/40 p-5"
      data-testid="stage-intro-example"
    >
      <p class="text-lg font-medium leading-relaxed text-text">
        <FractionText text={exampleText} />
      </p>
    </div>

    <div class="flex justify-end pt-2">
      <Button
        variant="primary"
        size="lg"
        data-testid="stage-intro-continue-btn"
        onclick={onContinue}
      >
        <Play class="h-4 w-4" aria-hidden="true" />
        <span>{primaryLabel ?? $_("block.introStartButton")}</span>
      </Button>
    </div>
  </Card>
</div>
