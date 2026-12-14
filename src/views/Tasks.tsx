import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { api, type Project, type Task } from "../lib/api";
import { todayStamp, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Empty, field, primary, quiet } from "../ui";

const columns = [
  { id: "todo", label: "To do" },
  { id: "doing", label: "Doing" },
  { id: "done", label: "Done" },
] as const;

const priorities = ["low", "normal", "high", "urgent"] as const;

export function Tasks() {
  const { toast, action, clearAction } = useShell();
  const titleRef = useRef<HTMLInputElement>(null);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectId, setProjectId] = useState("");
  const [todayOnly, setTodayOnly] = useState(false);
  const [board, setBoard] = useState(true);
  const [title, setTitle] = useState("");
  const [priority, setPriority] = useState("normal");
  const [due, setDue] = useState("");
  const [projectName, setProjectName] = useState("");
  const [hover, setHover] = useState("");

  const load = useCallback(async () => {
    try {
      const [nextTasks, nextProjects] = await Promise.all([
        api.tasks(projectId || undefined, undefined, todayOnly),
        api.projects(),
      ]);
      setTasks(nextTasks);
      setProjects(nextProjects);
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [projectId, todayOnly, toast]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void load();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [load]);

  useEffect(() => {
    if (action !== "new") return;
    clearAction();
    titleRef.current?.focus();
  }, [action, clearAction]);

  const add = async () => {
    if (!title.trim()) return;
    try {
      await api.saveTask({
        title: title.trim(),
        projectId: projectId || null,
        priority,
        dueDate: due || null,
        status: "todo",
      });
      setTitle("");
      setDue("");
      await load();
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const move = async (task: Task, status: string) => {
    if (task.status === status) return;
    try {
      await api.setTaskStatus(task.id, status);
      await load();
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const onPointerDown = (task: Task, event: ReactPointerEvent<HTMLElement>) => {
    if (!board) return;
    const startX = event.clientX;
    const startY = event.clientY;
    let moved = false;
    const target = event.currentTarget;
    target.setPointerCapture(event.pointerId);
    const movePointer = (ev: PointerEvent) => {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) > 6) moved = true;
      const under = document.elementFromPoint(ev.clientX, ev.clientY);
      const column = under?.closest("[data-column]")?.getAttribute("data-column") ?? "";
      setHover(column);
    };
    const up = (ev: PointerEvent) => {
      target.removeEventListener("pointermove", movePointer);
      target.removeEventListener("pointerup", up);
      const under = document.elementFromPoint(ev.clientX, ev.clientY);
      const column = under?.closest("[data-column]")?.getAttribute("data-column") ?? "";
      setHover("");
      if (moved && column) void move(task, column);
    };
    target.addEventListener("pointermove", movePointer);
    target.addEventListener("pointerup", up);
  };

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <button className={todayOnly ? primary : quiet} onClick={() => setTodayOnly((value) => !value)}>
          {todayOnly ? "Today" : "All open dates"}
        </button>
        <button className={quiet} onClick={() => setBoard((value) => !value)}>{board ? "List" : "Board"}</button>
        <select className={`${field} w-auto`} value={projectId} onChange={(event) => setProjectId(event.target.value)}>
          <option value="">Every project</option>
          {projects.map((project) => (
            <option key={project.id} value={project.id}>{project.name}</option>
          ))}
        </select>
        <form
          className="flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (!projectName.trim()) return;
            void api.createProject(projectName.trim(), "#d4652f").then(() => {
              setProjectName("");
              return load();
            }).catch((err: unknown) => toast(messageOf(err), "err"));
          }}
        >
          <input className={`${field} w-36`} placeholder="New project" value={projectName} onChange={(event) => setProjectName(event.target.value)} />
        </form>
      </div>

      <form
        className="grid gap-2 rounded-3xl border border-line bg-raised p-3 md:grid-cols-[1fr_140px_160px_auto]"
        onSubmit={(event) => {
          event.preventDefault();
          void add();
        }}
      >
        <input ref={titleRef} className={field} placeholder="Task title" value={title} onChange={(event) => setTitle(event.target.value)} />
        <select className={field} value={priority} onChange={(event) => setPriority(event.target.value)}>
          {priorities.map((item) => <option key={item} value={item}>{item}</option>)}
        </select>
        <input className={field} type="date" value={due} onChange={(event) => setDue(event.target.value)} />
        <button className={primary} type="submit">Add task</button>
        <p className="text-xs text-faint md:col-span-4">A due date reminds you at 9:00 that morning, even if the window is in the tray.</p>
      </form>

      {tasks.length === 0 ? (
        <Empty
          title={todayOnly ? "Nothing due today" : "No tasks yet"}
          body="Add a task with a due date. Today includes anything due on or before this date that is still open."
          action={<button className={quiet} onClick={() => setDue(todayStamp())}>Use today</button>}
        />
      ) : board ? (
        <div className="grid gap-3 md:grid-cols-3">
          {columns.map((column) => (
            <section
              key={column.id}
              data-column={column.id}
              className={`min-h-64 rounded-3xl border p-3 ${hover === column.id ? "border-copper bg-mint/40" : "border-line bg-raised/70"}`}
            >
              <h3 className="mb-2 text-xs uppercase tracking-[0.16em] text-faint">{column.label}</h3>
              <div className="grid gap-2">
                {tasks.filter((task) => task.status === column.id).map((task) => (
                  <article
                    key={task.id}
                    className="cursor-grab rounded-2xl border border-line bg-raised px-3 py-2"
                    onPointerDown={(event) => onPointerDown(task, event)}
                  >
                    <div className="text-sm font-medium">{task.title}</div>
                    <div className="mt-1 flex items-center justify-between text-xs text-faint">
                      <span>{task.priority}{task.dueDate ? ` · ${task.dueDate}` : ""}</span>
                      <button className="text-danger" onPointerDown={(event) => event.stopPropagation()} onClick={() => void api.deleteTask(task.id).then(load)}>
                        Delete
                      </button>
                    </div>
                  </article>
                ))}
              </div>
            </section>
          ))}
        </div>
      ) : (
        <ul className="grid gap-2">
          {tasks.map((task) => (
            <li key={task.id} className="flex flex-wrap items-center gap-2 rounded-2xl border border-line bg-raised px-3 py-2">
              <span className="min-w-40 flex-1 text-sm">{task.title}</span>
              <span className="text-xs text-faint">{task.dueDate || "No date"} · {task.priority}</span>
              <select className={`${field} w-auto`} value={task.status} onChange={(event) => void move(task, event.target.value)}>
                {columns.map((column) => <option key={column.id} value={column.id}>{column.label}</option>)}
              </select>
              <button className="text-xs text-danger" onClick={() => void api.deleteTask(task.id).then(load)}>Delete</button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
