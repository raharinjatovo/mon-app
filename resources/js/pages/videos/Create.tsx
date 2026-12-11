import { Head } from '@inertiajs/react';

import AppHeader from '../../components/AppHeader';
import UploadForm from '../../components/UploadForm';

export default function Create() {
    return (
        <>
            <Head title="Publier une vidéo" />

            <div className="min-h-screen bg-[#FDFDFC] text-[#1b1b18] dark:bg-[#0a0a0a] dark:text-[#EDEDEC]">
                <AppHeader />

                <main className="mx-auto w-full max-w-md p-6">
                    <h1 className="mb-6 text-xl font-medium">Publier une vidéo</h1>
                    <UploadForm />
                </main>
            </div>
        </>
    );
}
