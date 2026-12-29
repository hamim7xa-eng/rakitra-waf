// SPDX-License-Identifier: AGPL-3.0-only
import Activity from "@lucide/svelte/icons/activity";
import AppWindow from "@lucide/svelte/icons/app-window";
import House from "@lucide/svelte/icons/house";
import Server from "@lucide/svelte/icons/server";
import Settings from "@lucide/svelte/icons/settings";
import Shield from "@lucide/svelte/icons/shield";
import type { Component } from "svelte";

export type Page = {
  path: string;
  label: string;
  /** Needed to see it. */
  scope?: string;
  /** Loaded when it is opened (UI-05). Absent when it does not exist yet. */
  load?: () => Promise<{ default: Component }>;
};

type Section = {
  /** Where the menu leads. */
  path: string;
  label: string;
  icon: typeof House;
  pages: Page[];
  /** Shows one item of the list, below this path. */
  detail?: Page;
};

export const navigation: Section[] = [
  {
    path: "/",
    label: "Home",
    icon: House,
    pages: [
      {
        path: "/",
        label: "Home",
        load: () => import("../pages/home.svelte"),
      },
    ],
  },
  {
    path: "/apps",
    label: "Applications",
    icon: AppWindow,
    pages: [
      {
        path: "/apps",
        label: "Applications",
        scope: "apps:read",
        load: () => import("../pages/apps.svelte"),
      },
    ],
    detail: {
      path: "/apps/",
      label: "Applications",
      scope: "apps:read",
      load: () => import("../pages/app-detail.svelte"),
    },
  },
  {
    path: "/activity",
    label: "Activity",
    icon: Activity,
    pages: [
      {
        path: "/activity",
        label: "Events",
        scope: "events:read",
        load: () => import("../pages/event.svelte"),
      },
      {
        path: "/activity/incidents",
        label: "Incidents",
        scope: "events:read",
        load: () => import("../pages/incidents.svelte"),
      },
      {
        path: "/activity/false-positive",
        label: "Blocked by mistake?",
        scope: "events:read",
        load: () => import("../pages/false-positive.svelte"),
      },
      {
        path: "/activity/exceptions",
        label: "Exceptions",
        scope: "exceptions:read",
        load: () => import("../pages/exceptions.svelte"),
      },
      {
        path: "/activity/statistics",
        label: "Statistics",
        scope: "events:read",
        load: () => import("../pages/statistics.svelte"),
      },
    ],
    detail: {
      path: "/activity/incidents/",
      label: "Incidents",
      scope: "events:read",
      load: () => import("../pages/incident-detail.svelte"),
    },
  },
  {
    path: "/protection",
    label: "Protection",
    icon: Shield,
    pages: [
      {
        path: "/protection",
        label: "Rules",
        scope: "rules:read",
        load: () => import("../pages/rules.svelte"),
      },
      {
        path: "/protection/access",
        label: "IPs and countries",
        scope: "access:read",
        load: () => import("../pages/access.svelte"),
      },
      {
        path: "/protection/api",
        label: "API protection",
        scope: "config:read",
        load: () => import("../pages/api-schema.svelte"),
      },
      {
        path: "/protection/readiness",
        label: "Ready to block?",
        scope: "apps:read",
        load: () => import("../pages/readiness.svelte"),
      },
      {
        path: "/protection/replay",
        label: "Try a change",
        scope: "replay",
        load: () => import("../pages/replay.svelte"),
      },
      {
        path: "/protection/packages",
        label: "Rule packages",
        scope: "config:read",
        load: () => import("../pages/packages.svelte"),
      },
    ],
    detail: {
      path: "/protection/rules/",
      label: "Rules",
      scope: "config:read",
      load: () => import("../pages/rule-detail.svelte"),
    },
  },
  {
    path: "/server",
    label: "Server",
    icon: Server,
    pages: [
      {
        path: "/server",
        label: "Security check",
        scope: "doctor:read",
        load: () => import("../pages/doctor.svelte"),
      },
      {
        path: "/server/cluster",
        label: "Servers",
        scope: "config:read",
        load: () => import("../pages/cluster.svelte"),
      },
      {
        path: "/server/metrics",
        label: "Monitoring",
        scope: "config:write",
        load: () => import("../pages/metrics.svelte"),
      },
      {
        path: "/server/backup",
        label: "Backup",
        scope: "backup:write",
        load: () => import("../pages/backup.svelte"),
      },
      {
        path: "/server/updates",
        label: "Updates",
        scope: "update:write",
        load: () => import("../pages/updates.svelte"),
      },
    ],
  },
  {
    path: "/settings",
    label: "Settings",
    icon: Settings,
    pages: [
      {
        path: "/settings",
        label: "My account",
        load: () => import("../pages/account.svelte"),
      },
      {
        path: "/settings/users",
        label: "Users",
        scope: "accounts:write",
        load: () => import("../pages/users.svelte"),
      },
      {
        path: "/settings/token",
        label: "API tokens",
        scope: "accounts:write",
        load: () => import("../pages/token.svelte"),
      },
      {
        path: "/settings/notifications",
        label: "Notifications",
        scope: "config:write",
        load: () => import("../pages/notifications.svelte"),
      },
      {
        path: "/settings/advisor",
        label: "AI Advisor",
        scope: "config:write",
        load: () => import("../pages/advisor.svelte"),
      },
      {
        path: "/settings/data",
        label: "Data and privacy",
        scope: "config:write",
        load: () => import("../pages/data.svelte"),
      },
      {
        path: "/settings/configuration",
        label: "Configuration",
        scope: "config:read",
        load: () => import("../pages/configuration.svelte"),
      },
      {
        path: "/settings/audit",
        label: "Audit log",
        scope: "audit:read",
        load: () => import("../pages/audit.svelte"),
      },
    ],
  },
];

export const findPage = (path: string) => {
  for (const section of navigation) {
    const page =
      section.pages.find((page) => page.path === path) ??
      (section.detail && path.startsWith(section.detail.path)
        ? section.detail
        : undefined);
    if (page) return { section, page };
  }
  return {};
};
