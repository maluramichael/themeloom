import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";
import "../i18n";

// Without vitest globals the library does not clean up by itself.
afterEach(cleanup);
