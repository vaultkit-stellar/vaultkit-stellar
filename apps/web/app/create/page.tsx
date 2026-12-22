import type { Metadata } from "next";
import { PageHeader } from "@/components/ui";
import { CreateWizard } from "@/components/CreateWizard";

export const metadata: Metadata = { title: "Create a vault" };

export default function CreatePage() {
  return (
    <>
      <PageHeader title="Create a vault">
        Five short steps. The factory deploys your vault (and a stream strategy if you want one) in a single transaction on testnet. You become its admin and manager.
      </PageHeader>
      <CreateWizard />
    </>
  );
}
