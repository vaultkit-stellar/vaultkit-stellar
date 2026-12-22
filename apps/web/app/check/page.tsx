import type { Metadata } from "next";
import { Suspense } from "react";
import { Checker } from "@/components/Checker";
import { PageHeader, Spinner } from "@/components/ui";

export const metadata: Metadata = { title: "Vault checker" };

export default function CheckPage() {
  return (
    <>
      <PageHeader title="Vault checker">
        Paste the address of any SEP-56 vault on testnet. The checker reads its interface and simulates calls; it never asks you to sign anything. <strong>It is not an audit.</strong>
      </PageHeader>
      <Suspense fallback={<Spinner />}>
        <Checker />
      </Suspense>
    </>
  );
}
