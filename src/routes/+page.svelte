<script lang="ts">
  // Tela inicial PROVISÓRIA da Fase 3 (Modo Tela).
  // Cadastro completo de alunos, nivelamento na UI e Sessão Diária entram na Fase 4.
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import {
    CheckCircle2,
    Divide,
    Minus,
    Play,
    Plus,
    Sparkles,
    UserPlus,
    X,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    getProgressRepository,
    getStudentRepository,
    type Student,
    type StudentProgressOverview,
    type Track,
  } from "$lib/data";
  import { Badge, Button, Card, StateView, toastStore } from "$lib/ui";

  const SELECTED_STUDENT_KEY = "degrau:selectedStudentId";

  let students = $state<Student[]>([]);
  let selectedStudentId = $state("");
  let overview = $state<StudentProgressOverview | null>(null);
  let newStudentName = $state("");
  let creating = $state(false);
  let loading = $state(true);
  let loadError = $state(false);

  async function loadProgressFor(studentId: string) {
    if (!studentId) {
      overview = null;
      return;
    }
    try {
      const progressRepo = getProgressRepository();
      overview = await progressRepo.getProgress(studentId);
    } catch {
      loadError = true;
    }
  }

  async function loadInitialData() {
    loading = true;
    loadError = false;
    try {
      const studentRepo = getStudentRepository();
      const list = await studentRepo.listStudents();
      students = list;

      const remembered =
        typeof window !== "undefined"
          ? window.sessionStorage.getItem(SELECTED_STUDENT_KEY)
          : null;

      if (remembered && list.some((s) => s.id === remembered)) {
        selectedStudentId = remembered;
      } else if (list.length > 0) {
        selectedStudentId = list[0].id;
      } else {
        selectedStudentId = "";
      }

      if (selectedStudentId) {
        await loadProgressFor(selectedStudentId);
      } else {
        overview = null;
      }
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  async function handleSelectStudent(id: string) {
    selectedStudentId = id;
    if (typeof window !== "undefined") {
      window.sessionStorage.setItem(SELECTED_STUDENT_KEY, id);
    }
    await loadProgressFor(id);
  }

  async function handleCreateStudent(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = newStudentName.trim();
    if (!trimmed) {
      toastStore.push($_("home.studentNameRequired"), "gentle");
      return;
    }

    creating = true;
    try {
      const studentRepo = getStudentRepository();
      const created = await studentRepo.createStudent({ name: trimmed });
      newStudentName = "";
      students = await studentRepo.listStudents();
      await handleSelectStudent(created.id);
      toastStore.push(
        $_("home.studentCreatedToast", { values: { name: created.name } }),
        "success",
      );
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      toastStore.push(message, "gentle");
    } finally {
      creating = false;
    }
  }

  async function handleStartTrack(track: Track) {
    if (!selectedStudentId) return;
    if (typeof window !== "undefined") {
      window.sessionStorage.setItem(SELECTED_STUDENT_KEY, selectedStudentId);
    }
    const params = new URLSearchParams({
      studentId: selectedStudentId,
      track,
    });
    await goto(`/block?${params.toString()}`);
  }

  onMount(() => {
    void loadInitialData();
  });
</script>

<div class="space-y-6">
  <section class="space-y-2">
    <Badge variant="primary">
      <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
      <span>{$_("home.provisionalBadge")}</span>
    </Badge>
    <h1 class="text-3xl font-bold tracking-tight text-text">
      {$_("home.title")}
    </h1>
    <p class="max-w-2xl text-base text-text-muted">
      {$_("home.subtitle")}
    </p>
  </section>

  {#if loading}
    <StateView kind="loading" title={$_("app.initializing")} />
  {:else if loadError}
    <StateView
      kind="error"
      title={$_("home.loadErrorTitle")}
      description={$_("home.loadErrorDescription")}
      actionLabel={$_("home.retryAction")}
      onAction={loadInitialData}
    />
  {:else}
    <Card
      title={$_("home.studentSectionTitle")}
      subtitle={$_("home.studentSectionSubtitle")}
    >
      <div class="space-y-4">
        {#if students.length > 0}
          <div
            class="flex flex-wrap gap-2"
            role="radiogroup"
            aria-label={$_("home.selectStudentLabel")}
          >
            {#each students as student (student.id)}
              <Button
                variant={selectedStudentId === student.id
                  ? "primary"
                  : "secondary"}
                size="sm"
                role="radio"
                aria-checked={selectedStudentId === student.id}
                data-testid={`student-chip-${student.id}`}
                onclick={() => handleSelectStudent(student.id)}
              >
                {student.name}
              </Button>
            {/each}
          </div>
        {/if}

        <form
          onsubmit={handleCreateStudent}
          class="flex flex-col gap-3 sm:flex-row sm:items-end"
        >
          <div class="flex flex-1 flex-col gap-1.5">
            <label
              for="provisional-student-name"
              class="text-sm font-semibold text-text"
            >
              {$_("home.newStudentLabel")}
            </label>
            <input
              id="provisional-student-name"
              type="text"
              maxlength={80}
              autocomplete="off"
              bind:value={newStudentName}
              placeholder={$_("home.newStudentPlaceholder")}
              class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-base text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
            />
          </div>
          <Button type="submit" variant="secondary" loading={creating}>
            <UserPlus class="h-4 w-4" aria-hidden="true" />
            <span>{$_("home.createStudentButton")}</span>
          </Button>
        </form>
      </div>
    </Card>

    {#if students.length === 0 || !overview}
      <StateView
        kind="empty"
        title={$_("home.emptyStudentsTitle")}
        description={$_("home.emptyStudentsDescription")}
      />
    {:else}
      <Card
        title={$_("home.tracksSectionTitle")}
        subtitle={$_("home.tracksSectionSubtitle")}
      >
        <div class="grid gap-4 sm:grid-cols-2">
          {#each overview.tracks as item (item.track)}
            <article
              data-testid={`track-card-${item.track}`}
              class="flex flex-col justify-between gap-4 rounded-lg border border-border bg-surface-subtle/50 p-5"
            >
              <div class="space-y-3">
                <div class="flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2.5">
                    <div
                      class="flex h-10 w-10 items-center justify-center rounded-md bg-primary-subtle text-primary"
                      aria-hidden="true"
                    >
                      {#if item.track === "addition"}
                        <Plus class="h-5 w-5" />
                      {:else if item.track === "subtraction"}
                        <Minus class="h-5 w-5" />
                      {:else if item.track === "multiplication"}
                        <X class="h-5 w-5" />
                      {:else}
                        <Divide class="h-5 w-5" />
                      {/if}
                    </div>
                    <h3 class="text-lg font-bold text-text">
                      {$_(`track.${item.track}`)}
                    </h3>
                  </div>

                  {#if item.track_completed}
                    <Badge variant="success">
                      <CheckCircle2 class="h-3.5 w-3.5" aria-hidden="true" />
                      <span>{$_("home.trackCompletedBadge")}</span>
                    </Badge>
                  {:else if item.time_goal_tightened}
                    <Badge variant="info">
                      <span>{$_("home.tightenedGoalBadge")}</span>
                    </Badge>
                  {/if}
                </div>

                <div class="space-y-1">
                  <p class="text-xs font-medium text-text-muted">
                    {$_("home.currentStageLabel")}
                  </p>
                  <p
                    class="text-base font-semibold text-text"
                    data-testid={`track-stage-${item.track}`}
                  >
                    {$_(`stage.${item.current_stage}`)}
                  </p>
                  <p class="text-xs text-text-muted">
                    {#if item.last_block}
                      {$_("home.lastBlockSummary", {
                        values: {
                          percent: Math.floor(
                            (item.last_block.correct_count * 100) /
                              item.last_block.question_count,
                          ),
                        },
                      })}
                    {:else}
                      {$_("home.noBlocksYet")}
                    {/if}
                  </p>
                </div>
              </div>

              <Button
                variant="primary"
                class="w-full"
                data-testid={`start-track-${item.track}`}
                onclick={() => handleStartTrack(item.track)}
              >
                <Play class="h-4 w-4" aria-hidden="true" />
                <span>{$_("home.startBlockButton")}</span>
              </Button>
            </article>
          {/each}
        </div>
      </Card>
    {/if}
  {/if}
</div>
