import { Suspense } from "react";
import { BacktestDetail } from "@/components/backtest/BacktestDetail";
import { LoadingBlock } from "@/components/app/States";

export const metadata = { title: "Backtest" };

export default async function BacktestPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return (
    <Suspense fallback={<LoadingBlock label="Loading backtest…" />}>
      <BacktestDetail id={id} />
    </Suspense>
  );
}
