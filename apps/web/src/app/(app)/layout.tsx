import { AppShell } from "@/components/shell/AppShell";
import { EmergencyStopButton, HealthChip } from "@/components/app/GlobalControls";

export default function ProductLayout({ children }: { children: React.ReactNode }) {
  return (
    <AppShell health={<HealthChip />} headerActions={<EmergencyStopButton />}>
      {children}
    </AppShell>
  );
}
