export interface Component {
  name: string;
  version: string;
  license: string;
  use: string;
  file: string;
}

export interface AboutInfo {
  name: string;
  version: string;
  components: Component[];
}

export interface LicenseText {
  text: string;
  next: number | null;
}
