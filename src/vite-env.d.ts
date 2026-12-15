/// <reference types="vite/client" />

interface CapturePayload {
  index: number;
  path: string;
  imageWidth: number;
  imageHeight: number;
  mode?: string;
}

interface Window {
  __ONEKIT_SURFACE__?: string;
  __ONEKIT_CAPTURE__?: CapturePayload;
  __ONEKIT_SHOT__?: string;
}
